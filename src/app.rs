use crate::acli::AcliTracker;
use crate::board;
use crate::config::Config;
use crate::gh::GhCodeHost;
use crate::model::{Action, Board, Extra, Ticket};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant, SystemTime};

const REFRESH: Duration = Duration::from_secs(300);
const LOCAL: Duration = Duration::from_secs(5);

/// The `workitem view` data of one ticket, loaded when its detail view opens.
pub enum Fetch {
    Loading,
    Ready(Extra),
    Failed(String),
}

#[derive(PartialEq, Debug)]
pub enum Req {
    Board,
    Extra(String),
    Act(Action),
    Edit(String, String),
    Hunk(String),
    /// Show the PR at this URL in Hunk, with this cwd (empty means home).
    HunkPr(String, String),
    /// Read the git state of these worktrees.
    Git(Vec<String>),
    /// Edit config.toml in $EDITOR, then load it again.
    Config,
}

pub enum Msg {
    Board(Result<Board, String>),
    Extra(String, Result<Extra, String>),
    Git(Vec<(String, crate::local::Git)>),
}

/// The `?` help window: the selected row and the filter text. TYPING is true while `/` takes text.
#[derive(Default, Debug, PartialEq)]
pub struct Help {
    pub sel: usize,
    pub filter: String,
    pub typing: bool,
}

#[derive(Default)]
pub struct App {
    pub board: Option<Board>,
    pub loaded: Option<SystemTime>,
    pub loading: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub col: usize,
    pub row: usize,
    pub open: bool,
    /// The focused detail section, its selected row, and the section tab (only Activity has 2).
    pub section: usize,
    pub item: usize,
    pub sub: usize,
    pub scroll: u16,
    pub extra: HashMap<String, Fetch>,
    pub quit: bool,
    /// The last snapshot for notifications. The first network load sets it, so a start sends no old events.
    pub seen: Option<crate::notify::Snapshot>,
    pub events: Vec<(String, String)>,
    /// The git state of each worktree of the open ticket, by worktree path.
    pub git: HashMap<String, crate::local::Git>,
    /// The time of the current loop. The run loop sets it, so the view and `apply` do not read the clock.
    pub now: Option<SystemTime>,
    pub help: Option<Help>,
    /// True shows the full board, false only my tickets.
    pub all: bool,
    /// Only the tickets of this project, if set. `p` steps through the projects on the board.
    pub project: Option<String>,
}

impl App {
    /// The columns of the current view. Only the full view has the last stage.
    pub fn stages(&self) -> Vec<&String> {
        let Some(b) = &self.board else { return vec![] };
        b.stages.iter().filter(|s| self.all || *s != crate::model::STAGES[3]).collect()
    }

    /// The cards of column COL with their repo label. Ready for Release has one card for each repo of a ticket, sorted by repo.
    pub fn cards(&self, col: usize) -> Vec<(&str, &Ticket)> {
        let Some(b) = &self.board else { return vec![] };
        let Some(stage) = self.stages().get(col).copied() else { return vec![] };
        let tickets = b.tickets.iter().filter(|t| {
            &t.stage == stage && (self.all || !t.other) && self.project.as_ref().is_none_or(|p| project(&t.key) == p)
        });
        if stage != crate::model::STAGES[4] {
            return tickets.map(|t| ("", t)).collect();
        }
        let mut out: Vec<(&str, &Ticket)> = tickets
            .flat_map(|t| {
                let mut repos: Vec<&str> = t.prs.iter().map(|p| p.repo.as_str()).collect();
                repos.dedup();
                if repos.is_empty() {
                    repos.push("(no PR)");
                }
                repos.into_iter().map(move |r| (r, t))
            })
            .collect();
        out.sort_by(|a, b| (a.0, &a.1.key).cmp(&(b.0, &b.1.key)));
        out
    }

    /// The stage indexes of each column slot. The review stages share one slot, stacked.
    pub fn slots(&self) -> Vec<Vec<usize>> {
        let mut out: Vec<Vec<usize>> = vec![];
        for (i, s) in self.stages().iter().enumerate() {
            match out.last_mut() {
                Some(last) if s.starts_with("Review") && self.stages()[last[0]].starts_with("Review") => last.push(i),
                _ => out.push(vec![i]),
            }
        }
        out
    }

    /// The projects of the tickets on the board, sorted.
    pub fn projects(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.board.iter().flat_map(|b| &b.tickets).map(|t| project(&t.key)).collect();
        out.sort();
        out.dedup();
        out
    }

    fn slot(&self) -> usize {
        self.slots().iter().position(|s| s.contains(&self.col)).unwrap_or(0)
    }

    pub fn column(&self, col: usize) -> Vec<&Ticket> {
        self.cards(col).into_iter().map(|(_, t)| t).collect()
    }

    /// Moves the selection to KEY if the view shows it, else keeps the column and row in the view.
    fn select(&mut self, key: Option<String>) {
        for col in 0..self.stages().len() {
            if let Some(row) = self.column(col).iter().position(|t| Some(&t.key) == key.as_ref()) {
                (self.col, self.row) = (col, row);
                return;
            }
        }
        self.col = self.col.min(self.stages().len().saturating_sub(1));
        self.row = self.row.min(self.column(self.col).len().saturating_sub(1));
    }

    pub fn selected(&self) -> Option<&Ticket> {
        self.column(self.col).get(self.row).copied()
    }

    fn want_extra(&mut self) -> Vec<Req> {
        match self.selected().map(|t| t.key.clone()) {
            Some(key) if self.open && !self.extra.contains_key(&key) => {
                self.extra.insert(key.clone(), Fetch::Loading);
                vec![Req::Extra(key)]
            }
            _ => vec![],
        }
    }

    fn rows(&self) -> usize {
        self.selected().map_or(0, |t| crate::detail::rows(self, t, self.section).len())
    }

    fn go(&mut self, section: usize) -> Vec<Req> {
        (self.section, self.item, self.scroll) = (section, 0, 0);
        let mut reqs = self.want_extra();
        reqs.extend(self.want_git());
        reqs
    }

    /// The request for the git state of each worktree of the open ticket.
    pub fn want_git(&self) -> Vec<Req> {
        let Some(t) = self.selected().filter(|_| self.open) else { return vec![] };
        let wts: Vec<String> = t.local.repos.iter().map(|r| r.wt.clone()).filter(|w| !w.is_empty()).collect();
        if wts.is_empty() { vec![] } else { vec![Req::Git(wts)] }
    }

    /// The request of Enter on the selected row of the detail view.
    fn enter(&mut self) -> Vec<Req> {
        let Some(t) = self.selected() else { return vec![] };
        if self.section == 2
            && let Some(r) = t.local.repos.get(self.item)
        {
            if t.local.agents.get(self.item).cloned().flatten().is_none() {
                self.error = Some(format!("no Claude session runs in {}", if r.wt.is_empty() { &r.repo } else { &r.wt }));
                return vec![];
            }
            return vec![Req::Act(Action::Focus { id: "session".into(), label: "Go to session".into(), dir: r.wt.clone() })];
        }
        if self.section == 5
            && let Some(l) = crate::detail::links(self, t).get(self.item)
        {
            let key = l.key.clone();
            let href = t.url.rsplit_once('/').map(|(site, _)| format!("{site}/{key}"));
            for col in 0..self.stages().len() {
                if let Some(row) = self.column(col).iter().position(|x| x.key == key) {
                    (self.col, self.row) = (col, row);
                    return self.go(0);
                }
            }
            return href.map(|href| vec![Req::Act(Action::Link { id: "jira".into(), label: format!("Open {key}"), href })]).unwrap_or_default();
        }
        if self.section == 3
            && let Some(p) = t.prs.get(self.item)
        {
            return vec![Req::Act(Action::Link { id: "pr".into(), label: "Open PR".into(), href: p.url.clone() })];
        }
        vec![]
    }

    /// Returns the action that KEY runs on the selected ticket: `s` start, `v` review, `c` coordinator, `o` Jira.
    pub fn action(&self, key: char) -> Option<&Action> {
        let acts = &self.selected()?.actions;
        let by = |id: &str| acts.iter().find(|a| a.id() == id);
        match key {
            's' => by("start"),
            'c' => by("coordinator"),
            'o' => by("jira"),
            'v' => by("review-all").or_else(|| acts.iter().find(|a| matches!(a, Action::Command { id, .. } if id.starts_with("review-")))),
            _ => None,
        }
    }

    /// The keys of the help window, as lazygit: j/k move, Enter runs the key, `/` filters, Esc closes.
    fn help_key(&mut self, code: KeyCode) -> Vec<Req> {
        let Some(h) = self.help.as_ref() else { return vec![] };
        let rows = crate::keys::filtered(self, &h.filter);
        let Some(h) = self.help.as_mut() else { return vec![] };
        if h.typing {
            match code {
                KeyCode::Char(c) => {
                    h.filter.push(c);
                    h.sel = 0;
                }
                KeyCode::Backspace => {
                    h.filter.pop();
                    h.sel = 0;
                }
                KeyCode::Enter => h.typing = false,
                KeyCode::Esc => *h = Help::default(),
                _ => {}
            }
            return vec![];
        }
        match code {
            KeyCode::Char('j') | KeyCode::Down => h.sel = (h.sel + 1).min(rows.len().saturating_sub(1)),
            KeyCode::Char('k') | KeyCode::Up => h.sel = h.sel.saturating_sub(1),
            KeyCode::Char('/') => h.typing = true,
            KeyCode::Enter => {
                let run = rows.get(h.sel).map(|b| b.code);
                self.help = None;
                return run.map_or_else(Vec::new, |c| self.key(c));
            }
            KeyCode::Esc | KeyCode::Char('q' | '?') => self.help = None,
            _ => {}
        }
        vec![]
    }

    pub fn key(&mut self, code: KeyCode) -> Vec<Req> {
        self.notice = None;
        if self.help.is_some() {
            return self.help_key(code);
        }
        match code {
            KeyCode::Char('?') => self.help = Some(Help::default()),
            KeyCode::Char('C') => return vec![Req::Config],
            KeyCode::Char('h') if self.open && self.section == 3 => {
                let Some(p) = self.selected().and_then(|t| t.prs.get(self.item)) else { return vec![] };
                return vec![Req::HunkPr(p.url.clone(), p.root.clone().unwrap_or_default())];
            }
            KeyCode::Char(c @ ('e' | 'h')) if c == 'e' || self.open => {
                let Some(t) = self.selected() else { return vec![] };
                return match (&t.ticket_dir, c) {
                    (Some(d), 'e') => vec![Req::Edit(d.clone(), t.key.clone())],
                    (Some(d), _) => vec![Req::Hunk(d.clone())],
                    (None, _) => {
                        self.error = Some(format!("{} has no ticket folder. Press s to start the coordinator", t.key));
                        vec![]
                    }
                };
            }
            KeyCode::Char(c @ ('s' | 'v' | 'c' | 'o')) => {
                return match self.action(c) {
                    Some(a) => vec![Req::Act(a.clone())],
                    None => {
                        let key = self.selected().map(|t| t.key.clone()).unwrap_or_default();
                        self.error = Some(if c == 'c' { format!("{key} has no coordinator. Press s to start it") } else { format!("no `{c}` action on {key}") });
                        vec![]
                    }
                };
            }
            KeyCode::Char('r') => {
                self.extra.clear();
                let mut reqs = if self.loading { vec![] } else { vec![Req::Board] };
                self.loading = true;
                reqs.extend(self.want_extra());
                return reqs;
            }
            KeyCode::Char('a') if !self.open => {
                let key = self.selected().map(|t| t.key.clone());
                let stage = self.stages().get(self.col).map(|s| s.to_string());
                self.all = !self.all;
                self.col = self.stages().iter().position(|s| Some(*s) == stage.as_ref()).unwrap_or(self.col.saturating_sub(1));
                self.select(key);
            }
            KeyCode::Char('p') if !self.open => {
                let key = self.selected().map(|t| t.key.clone());
                let all = self.projects();
                let next = match &self.project {
                    None => all.first(),
                    Some(p) => all.iter().skip_while(|x| *x != p).nth(1),
                };
                self.project = next.map(|s| s.to_string());
                self.select(key);
            }
            KeyCode::Char('q') | KeyCode::Esc | KeyCode::Char('b') if self.open => self.open = false,
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Enter if self.open => return self.enter(),
            KeyCode::Enter | KeyCode::Char('b') if !self.open && self.selected().is_some() => {
                self.open = true;
                return self.go(self.section);
            }
            KeyCode::Char(d @ '1'..='6') if self.open => return self.go(d as usize - '1' as usize),
            KeyCode::Tab if self.open => return self.go((self.section + 1) % crate::detail::SECTIONS.len()),
            KeyCode::BackTab if self.open => return self.go((self.section + crate::detail::SECTIONS.len() - 1) % crate::detail::SECTIONS.len()),
            KeyCode::Char('[' | ']') if self.open && self.section == crate::detail::ACTIVITY => {
                self.sub ^= 1;
                return self.go(self.section);
            }
            KeyCode::Char('j') | KeyCode::Down if self.open => {
                self.item = (self.item + 1).min(self.rows().saturating_sub(1));
                self.scroll = 0;
            }
            KeyCode::Char('k') | KeyCode::Up if self.open => {
                self.item = self.item.saturating_sub(1);
                self.scroll = 0;
            }
            KeyCode::Char('J') | KeyCode::PageDown if self.open => self.scroll = self.scroll.saturating_add(if code == KeyCode::PageDown { 10 } else { 1 }),
            KeyCode::Char('K') | KeyCode::PageUp if self.open => self.scroll = self.scroll.saturating_sub(if code == KeyCode::PageUp { 10 } else { 1 }),
            KeyCode::Char('j') | KeyCode::Down => {
                let stack = &self.slots()[self.slot()];
                if self.row + 1 >= self.column(self.col).len() && stack.last() != Some(&self.col) {
                    (self.col, self.row) = (self.col + 1, 0);
                } else {
                    self.row = (self.row + 1).min(self.column(self.col).len().saturating_sub(1));
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.row == 0 && self.slots()[self.slot()][0] != self.col {
                    self.col -= 1;
                    self.row = self.column(self.col).len().saturating_sub(1);
                } else {
                    self.row = self.row.saturating_sub(1);
                }
            }
            KeyCode::Char('l') | KeyCode::Right if !self.open => {
                if let Some(s) = self.slots().get(self.slot() + 1) {
                    (self.col, self.row) = (s[0], 0);
                }
            }
            KeyCode::Char('h') | KeyCode::Left if !self.open => {
                if let Some(s) = self.slot().checked_sub(1).map(|i| self.slots()[i].clone()) {
                    (self.col, self.row) = (s[0], 0);
                }
            }
            _ => {}
        }
        vec![]
    }

    /// Compares the board with the last snapshot and queues the events. With no snapshot, it only records one if SEED.
    pub fn observe(&mut self, seed: bool) {
        let Some(b) = &self.board else { return };
        let now = crate::notify::snapshot(b);
        match &self.seen {
            Some(old) => self.events.extend(crate::notify::events(old, &now, b)),
            None if !seed => return,
            None => {}
        }
        self.seen = Some(now);
    }

    pub fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::Board(Ok(b)) => {
                self.board = Some(b);
                self.loaded = self.now;
                self.loading = false;
                self.error = None;
                self.row = self.row.min(self.column(self.col).len().saturating_sub(1));
                self.observe(true);
            }
            Msg::Board(Err(e)) => {
                self.loading = false;
                self.error = Some(e);
            }
            Msg::Git(states) => self.git.extend(states),
            Msg::Extra(key, Ok(x)) => {
                self.extra.insert(key, Fetch::Ready(x));
            }
            Msg::Extra(key, Err(e)) => {
                self.error = Some(e.clone());
                self.extra.insert(key, Fetch::Failed(e));
            }
        }
    }
}

fn spawn(req: Req, cfg: &Config, tx: &Sender<Msg>) {
    let (cfg, tx) = (cfg.clone(), tx.clone());
    std::thread::spawn(move || {
        let msg = match req {
            Req::Board => {
                let host = GhCodeHost { org: cfg.github.org.clone() };
                Msg::Board(board::load(&cfg, &AcliTracker, &host).inspect(|b| {
                    let _ = board::save(b);
                }))
            }
            Req::Extra(key) => {
                let x = board::extra(&AcliTracker, &key);
                Msg::Extra(key, x)
            }
            Req::Git(wts) => Msg::Git(wts.into_iter().filter_map(|w| crate::local::git_state(&w).map(|g| (w, g))).collect()),
            Req::Act(_) | Req::Edit(..) | Req::Hunk(_) | Req::HunkPr(..) | Req::Config => return,
        };
        let _ = tx.send(msg);
    });
}

pub fn run(mut cfg: Config) -> std::io::Result<()> {
    let mut app = App::default();
    if let Some((b, at)) = board::cached() {
        app.board = Some(b);
        app.loaded = Some(at);
    }
    let (tx, rx) = channel();
    let mut terminal = ratatui::init();
    let result = (|| {
        let mut last = Instant::now();
        let mut last_local = Instant::now();
        let briefs = crate::local::briefs_dir();
        app.loading = true;
        spawn(Req::Board, &cfg, &tx);
        while !app.quit {
            app.now = Some(SystemTime::now());
            terminal.draw(|f| crate::ui::draw(f, &app))?;
            if event::poll(Duration::from_millis(250))?
                && let Event::Key(k) = event::read()?
                && k.kind == KeyEventKind::Press
            {
                for req in app.key(k.code) {
                    match &req {
                        Req::Config => {
                            let path = crate::config::config_path();
                            let before = std::fs::read_to_string(&path).unwrap_or_default();
                            ratatui::restore();
                            let res = crate::edit::open(&path, &crate::edit::editor());
                            terminal = ratatui::init();
                            match res.and_then(|()| crate::config::load()) {
                                Err(e) => app.error = Some(format!("{e}. devboard keeps the old config")),
                                Ok(_) if std::fs::read_to_string(&path).unwrap_or_default() == before => app.notice = Some("config unchanged".into()),
                                Ok(new) => {
                                    cfg = new;
                                    app.notice = Some("config saved. Refreshing".into());
                                    app.loading = true;
                                    spawn(Req::Board, &cfg, &tx);
                                }
                            }
                        }
                        Req::Edit(dir, key) => {
                        ratatui::restore();
                        let res = crate::edit::edit(std::path::Path::new(dir), key, &crate::edit::editor());
                        terminal = ratatui::init();
                        match res {
                            Ok(crate::edit::Edit::Unchanged) => app.notice = Some("PLAN.md unchanged".into()),
                            Ok(crate::edit::Edit::Conflict(p)) => {
                                app.error = Some(format!("PLAN.md changed while you edited. Your text is in {}", p.display()))
                            }
                            Ok(crate::edit::Edit::Saved) => match crate::actions::run(&crate::actions::edited_prompt(dir, key)) {
                                Ok(()) => app.notice = Some("PLAN.md saved. The coordinator got the change".into()),
                                Err(e) => app.error = Some(format!("PLAN.md saved, but the prompt failed: {e}")),
                            },
                            Err(e) => app.error = Some(e),
                        }
                        }
                        Req::Hunk(dir) => {
                            if let Err(e) = crate::actions::run(&crate::actions::hunk(dir)) {
                                app.error = Some(e);
                            }
                        }
                        Req::HunkPr(url, dir) => {
                            let dir = if dir.is_empty() { std::env::var("HOME").unwrap_or_default() } else { dir.clone() };
                            if let Err(e) = crate::actions::run(&crate::actions::hunk_pr(url, &dir)) {
                                app.error = Some(e);
                            }
                        }
                        Req::Act(a) => match crate::actions::plan(a, &cfg, &crate::local::panes()).and_then(|v| crate::actions::run(&v)) {
                            Ok(()) => app.notice = Some(format!("{}: done", a.label())),
                            Err(e) => app.error = Some(e),
                        },
                        Req::Board => {
                            last = Instant::now();
                            spawn(req, &cfg, &tx);
                        }
                        Req::Extra(_) | Req::Git(_) => spawn(req, &cfg, &tx),
                    }
                }
            }
            while let Ok(msg) = rx.try_recv() {
                app.apply(msg);
            }
            if last_local.elapsed() >= LOCAL
                && let Some(b) = app.board.as_mut()
            {
                last_local = Instant::now();
                let panes = crate::local::panes();
                board::local(b, &cfg, &briefs, &panes);
                for req in app.want_git() {
                    spawn(req, &cfg, &tx);
                }
                app.observe(false);
            }
            for (title, body) in std::mem::take(&mut app.events) {
                if let Err(e) = crate::actions::run(&[crate::notify::argv(&title, &body)]) {
                    app.error = Some(e);
                }
            }
            if !app.loading && last.elapsed() >= REFRESH {
                last = Instant::now();
                app.loading = true;
                spawn(Req::Board, &cfg, &tx);
            }
        }
        Ok(())
    })();
    ratatui::restore();
    result
}

fn project(key: &str) -> &str {
    key.rsplit_once('-').map_or(key, |(p, _)| p)
}
