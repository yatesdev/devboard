use crate::acli::AcliTracker;
use crate::board;
use crate::config::Config;
use crate::gh::GhCodeHost;
use crate::model::{Action, Board, CommentView, Ticket};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant, SystemTime};

const REFRESH: Duration = Duration::from_secs(300);
const LOCAL: Duration = Duration::from_secs(5);

pub enum Comments {
    Loading,
    Ready(Vec<CommentView>),
    Failed(String),
}

#[derive(PartialEq, Debug)]
pub enum Req {
    Board,
    Comments(String),
    Act(Action),
    Edit(String, String),
    Hunk(String),
}

pub enum Msg {
    Board(Result<Board, String>),
    Comments(String, Result<Vec<CommentView>, String>),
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
    pub tab: usize,
    pub scroll: u16,
    pub comments: HashMap<String, Comments>,
    pub quit: bool,
    /// The last snapshot for notifications. The first network load sets it, so a start sends no old events.
    pub seen: Option<crate::notify::Snapshot>,
    pub events: Vec<(String, String)>,
}

impl App {
    pub fn column(&self, col: usize) -> Vec<&Ticket> {
        let Some(b) = &self.board else { return vec![] };
        let Some(stage) = b.stages.get(col) else { return vec![] };
        b.tickets.iter().filter(|t| &t.stage == stage).collect()
    }

    pub fn selected(&self) -> Option<&Ticket> {
        self.column(self.col).get(self.row).copied()
    }

    fn want_comments(&mut self) -> Vec<Req> {
        match self.selected().map(|t| t.key.clone()) {
            Some(key) if self.open && self.tab == 1 && !self.comments.contains_key(&key) => {
                self.comments.insert(key.clone(), Comments::Loading);
                vec![Req::Comments(key)]
            }
            _ => vec![],
        }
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

    pub fn key(&mut self, code: KeyCode) -> Vec<Req> {
        self.notice = None;
        match code {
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
                        self.error = Some(format!("no `{c}` action on this ticket"));
                        vec![]
                    }
                };
            }
            KeyCode::Char('r') => {
                self.comments.clear();
                let mut reqs = if self.loading { vec![] } else { vec![Req::Board] };
                self.loading = true;
                reqs.extend(self.want_comments());
                return reqs;
            }
            KeyCode::Char('q') | KeyCode::Esc | KeyCode::Char('b') if self.open => self.open = false,
            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
            KeyCode::Enter | KeyCode::Char('b') if !self.open && self.selected().is_some() => {
                self.open = true;
                self.scroll = 0;
                return self.want_comments();
            }
            KeyCode::Tab | KeyCode::BackTab if self.open => {
                self.tab = if code == KeyCode::Tab { (self.tab + 1) % 3 } else { (self.tab + 2) % 3 };
                self.scroll = 0;
                return self.want_comments();
            }
            KeyCode::Char('j') | KeyCode::Down if self.open => self.scroll = self.scroll.saturating_add(1),
            KeyCode::Char('k') | KeyCode::Up if self.open => self.scroll = self.scroll.saturating_sub(1),
            KeyCode::Char('j') | KeyCode::Down => self.row = (self.row + 1).min(self.column(self.col).len().saturating_sub(1)),
            KeyCode::Char('k') | KeyCode::Up => self.row = self.row.saturating_sub(1),
            KeyCode::Char('l') | KeyCode::Right if !self.open => {
                self.col = (self.col + 1).min(self.board.as_ref().map_or(0, |b| b.stages.len()).saturating_sub(1));
                self.row = 0;
            }
            KeyCode::Char('h') | KeyCode::Left if !self.open => {
                self.col = self.col.saturating_sub(1);
                self.row = 0;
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
                self.loaded = Some(SystemTime::now());
                self.loading = false;
                self.error = None;
                self.row = self.row.min(self.column(self.col).len().saturating_sub(1));
                self.observe(true);
            }
            Msg::Board(Err(e)) => {
                self.loading = false;
                self.error = Some(e);
            }
            Msg::Comments(key, Ok(c)) => {
                self.comments.insert(key, Comments::Ready(c));
            }
            Msg::Comments(key, Err(e)) => {
                self.error = Some(e.clone());
                self.comments.insert(key, Comments::Failed(e));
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
            Req::Comments(key) => {
                let c = board::comments(&AcliTracker, &key);
                Msg::Comments(key, c)
            }
            Req::Act(_) | Req::Edit(..) | Req::Hunk(_) => return,
        };
        let _ = tx.send(msg);
    });
}

pub fn run(cfg: Config) -> std::io::Result<()> {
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
            terminal.draw(|f| crate::ui::draw(f, &app))?;
            if event::poll(Duration::from_millis(250))?
                && let Event::Key(k) = event::read()?
                && k.kind == KeyEventKind::Press
            {
                for req in app.key(k.code) {
                    if let Req::Edit(dir, key) = &req {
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
                        continue;
                    }
                    if let Req::Hunk(dir) = &req {
                        if let Err(e) = crate::actions::run(&crate::actions::hunk(dir)) {
                            app.error = Some(e);
                        }
                        continue;
                    }
                    if let Req::Act(a) = &req {
                        match crate::actions::plan(a, &cfg, &crate::local::panes()).and_then(|v| crate::actions::run(&v)) {
                            Ok(()) => app.notice = Some(format!("{}: done", a.label())),
                            Err(e) => app.error = Some(e),
                        }
                        continue;
                    }
                    if req == Req::Board {
                        last = Instant::now();
                    }
                    spawn(req, &cfg, &tx);
                }
            }
            while let Ok(msg) = rx.try_recv() {
                app.apply(msg);
            }
            if last_local.elapsed() >= LOCAL
                && let Some(b) = app.board.as_mut()
            {
                last_local = Instant::now();
                board::local(b, &cfg, &briefs, &crate::local::panes());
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
