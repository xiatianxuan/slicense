use crate::models::ProjectInfo;
use crate::core::CompatibilityChecker;
use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{BarChart, Block, Borders, Gauge, List, ListItem, ListState, Paragraph, Tabs},
    Frame, Terminal,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Dependencies,
    Distribution,
    Compatibility,
}

pub struct TuiApp {
    project: ProjectInfo,
    active_tab: Tab,
    dep_list_state: RefCell<ListState>,
    search_query: String,
    search_mode: bool,
    filtered_indices: Vec<usize>,
}

impl TuiApp {
    pub fn new(project: ProjectInfo) -> Self {
        let filtered_indices: Vec<usize> = (0..project.dependencies.len()).collect();
        let mut dep_list_state = ListState::default();
        if !project.dependencies.is_empty() {
            dep_list_state.select(Some(0));
        }
        Self {
            project,
            active_tab: Tab::Dependencies,
            dep_list_state: RefCell::new(dep_list_state),
            search_query: String::new(),
            search_mode: false,
            filtered_indices,
        }
    }

    pub fn run(&mut self) -> Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        let result = self.run_app(&mut terminal);

        // 清理终端状态，但始终返回原始错误
        let _ = disable_raw_mode();
        let _ = execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        );
        let _ = terminal.show_cursor();

        result
    }

    fn run_app(&mut self, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        loop {
            terminal.draw(|f| self.ui(f))?;

            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                if self.search_mode {
                    match key.code {
                        KeyCode::Esc => {
                            self.search_mode = false;
                            self.search_query.clear();
                            self.update_filter();
                        }
                        KeyCode::Enter => {
                            self.search_mode = false;
                        }
                        KeyCode::Char(c) => {
                            self.search_query.push(c);
                            self.update_filter();
                        }
                        KeyCode::Backspace => {
                            self.search_query.pop();
                            self.update_filter();
                        }
                        _ => {}
                    }
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') => return Ok(()),
                    KeyCode::Tab => {
                        self.active_tab = match self.active_tab {
                            Tab::Dependencies => Tab::Distribution,
                            Tab::Distribution => Tab::Compatibility,
                            Tab::Compatibility => Tab::Dependencies,
                        };
                    }
                    KeyCode::BackTab => {
                        self.active_tab = match self.active_tab {
                            Tab::Dependencies => Tab::Compatibility,
                            Tab::Distribution => Tab::Dependencies,
                            Tab::Compatibility => Tab::Distribution,
                        };
                    }
                    KeyCode::Char('/') => {
                        self.search_mode = true;
                        self.search_query.clear();
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        if self.active_tab == Tab::Dependencies {
                            let i = self
                                .dep_list_state
                                .borrow()
                                .selected()
                                .map(|i| {
                                    if i >= self.filtered_indices.len().saturating_sub(1) {
                                        0
                                    } else {
                                        i + 1
                                    }
                                })
                                .unwrap_or(0);
                            self.dep_list_state.borrow_mut().select(Some(i));
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        if self.active_tab == Tab::Dependencies {
                            let i = self
                                .dep_list_state
                                .borrow()
                                .selected()
                                .map(|i| {
                                    if i == 0 {
                                        self.filtered_indices.len().saturating_sub(1)
                                    } else {
                                        i - 1
                                    }
                                })
                                .unwrap_or(0);
                            self.dep_list_state.borrow_mut().select(Some(i));
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn update_filter(&mut self) {
        let query = self.search_query.to_lowercase();
        if query.is_empty() {
            self.filtered_indices = (0..self.project.dependencies.len()).collect();
        } else {
            self.filtered_indices = self
                .project
                .dependencies
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    d.name.to_lowercase().contains(&query)
                        || d.license
                            .as_ref()
                            .map(|l| l.to_string().to_lowercase().contains(&query))
                            .unwrap_or(false)
                })
                .map(|(i, _)| i)
                .collect();
        }
        if !self.filtered_indices.is_empty() {
            self.dep_list_state.borrow_mut().select(Some(0));
        }
    }

    fn ui(&self, f: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(f.area());

        // 标题
        let title = format!(
            " 📋 slicense — {} v{} ",
            self.project.name,
            self.project.version
        );
        let title_block = Paragraph::new(title)
            .style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )
            .block(Block::default().borders(Borders::ALL));
        f.render_widget(title_block, chunks[0]);

        // Tab 栏
        let tab_titles = vec!["📦 Dependencies", "📊 Distribution", "⚠️  Compatibility"];
        let tabs = Tabs::new(tab_titles)
            .block(Block::default().borders(Borders::ALL).title("Navigation"))
            .select(match self.active_tab {
                Tab::Dependencies => 0,
                Tab::Distribution => 1,
                Tab::Compatibility => 2,
            })
            .style(Style::default().fg(Color::White))
            .highlight_style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            );
        f.render_widget(tabs, chunks[1]);

        // 内容区域
        match self.active_tab {
            Tab::Dependencies => self.render_dependencies(f, chunks[2]),
            Tab::Distribution => self.render_distribution(f, chunks[2]),
            Tab::Compatibility => self.render_compatibility(f, chunks[2]),
        }

        // 状态栏
        let status = if self.search_mode {
            format!(" 🔍 Search: {} (Esc to cancel, Enter to confirm)", self.search_query)
        } else {
            format!(
                " Tab: switch | ↑↓/jk: navigate | /: search | q: quit | Deps: {} | License: {}",
                self.project.dependencies.len(),
                self.project.license.as_ref().map(|l| l.to_string()).unwrap_or_else(|| "N/A".to_string())
            )
        };
        let status_bar = Paragraph::new(status).style(Style::default().fg(Color::DarkGray));
        f.render_widget(status_bar, chunks[3]);
    }

    fn render_dependencies(&self, f: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .filtered_indices
            .iter()
            .map(|&i| {
                let dep = &self.project.dependencies[i];
                let license_str = dep
                    .license
                    .as_ref()
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "UNKNOWN".to_string());

                let license_style = if dep.license.is_none() {
                    Style::default().fg(Color::Red)
                } else if dep.license.as_ref().map_or(false, |l| l.is_copyleft()) {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default().fg(Color::Green)
                };

                let direct_tag = if dep.is_direct {
                    Span::styled(" [direct]", Style::default().fg(Color::Cyan))
                } else {
                    Span::styled(" [transitive]", Style::default().fg(Color::DarkGray))
                };

                ListItem::new(Line::from(vec![
                    Span::styled(
                        format!("{} v{}", dep.name, dep.version),
                        Style::default().fg(Color::White),
                    ),
                    Span::styled(format!("  ⚖ {}", license_str), license_style),
                    direct_tag,
                ]))
            })
            .collect();

        let filter_info = if !self.search_query.is_empty() {
            format!(
                "Dependencies (filtered: {}/{})",
                self.filtered_indices.len(),
                self.project.dependencies.len()
            )
        } else {
            format!("Dependencies ({})", self.project.dependencies.len())
        };

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(filter_info))
            .highlight_style(
                Style::default()
                    .bg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("▶ ");

        // Borrow state mutably for render_stateful_widget
        f.render_stateful_widget(list, area, &mut self.dep_list_state.borrow_mut());
    }

    fn render_distribution(&self, f: &mut Frame, area: Rect) {
        let mut license_counts: HashMap<String, usize> = HashMap::new();
        for dep in &self.project.dependencies {
            let license = dep
                .license
                .as_ref()
                .map(|l| l.to_string())
                .unwrap_or_else(|| "UNKNOWN".to_string());
            *license_counts.entry(license).or_insert(0) += 1;
        }

        let mut sorted: Vec<_> = license_counts.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1));

        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);

        // 左侧：条形图
        let bar_data: Vec<(&str, u64)> = sorted
            .iter()
            .take(10)
            .map(|(name, count)| (name.as_str(), *count as u64))
            .collect();

        let barchart = BarChart::default()
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("License Distribution"),
            )
            .data(&bar_data)
            .bar_width(1)
            .max(4);

        f.render_widget(barchart, chunks[0]);

        // 右侧：列表
        let items: Vec<ListItem> = sorted
            .iter()
            .map(|(name, count)| {
                let pct = (*count as f64 / self.project.dependencies.len() as f64 * 100.0) as u32;
                ListItem::new(Line::from(vec![
                    Span::styled(
                        format!("{:<20}", name),
                        Style::default().fg(Color::White),
                    ),
                    Span::styled(
                        format!(" {:>4} ({:>3}%)", count, pct),
                        Style::default().fg(Color::Cyan),
                    ),
                ]))
            })
            .collect();

        let list = List::new(items).block(
            Block::default()
                .borders(Borders::ALL)
                .title("License Counts"),
        );
        f.render_widget(list, chunks[1]);
    }

    fn render_compatibility(&self, f: &mut Frame, area: Rect) {
        let checker = CompatibilityChecker::new(false);
        let report = checker.check(&self.project);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(0)])
            .split(area);

        // 状态指示
        let (status_text, status_color) = match &report {
            Ok(r) if r.is_compatible => ("✅ COMPATIBLE", Color::Green),
            Ok(_) => ("⚠️  WARNINGS FOUND", Color::Yellow),
            Err(_) => ("❌ ERROR", Color::Red),
        };

        let gauge = Gauge::default()
            .block(Block::default().borders(Borders::ALL).title("Status"))
            .gauge_style(Style::default().fg(status_color).bg(Color::Black))
            .label(status_text)
            .ratio(1.0);
        f.render_widget(gauge, chunks[0]);

        // 详情
        let mut lines: Vec<Line> = Vec::new();

        if let Ok(r) = &report {
            if !r.errors.is_empty() {
                lines.push(Line::from(vec![Span::styled(
                    "Errors:",
                    Style::default()
                        .fg(Color::Red)
                        .add_modifier(Modifier::BOLD),
                )]));
                for err in &r.errors {
                    lines.push(Line::from(vec![
                        Span::styled("  ✗ ", Style::default().fg(Color::Red)),
                        Span::raw(format!(
                            "{} ({}) ↔ {} ({})",
                            err.package1, err.license1, err.package2, err.license2
                        )),
                    ]));
                }
            }

            if !r.warnings.is_empty() {
                lines.push(Line::from(vec![Span::styled(
                    "Warnings:",
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )]));
                for warn in &r.warnings {
                    lines.push(Line::from(vec![
                        Span::styled("  ⚠ ", Style::default().fg(Color::Yellow)),
                        Span::raw(format!("{}: {}", warn.package, warn.message)),
                    ]));
                }
            }

            if !r.suggestions.is_empty() {
                lines.push(Line::from(vec![Span::styled(
                    "Suggestions:",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )]));
                for sug in &r.suggestions {
                    lines.push(Line::from(vec![
                        Span::styled("  → ", Style::default().fg(Color::Cyan)),
                        Span::raw(sug),
                    ]));
                }
            }

            if r.is_compatible && r.warnings.is_empty() {
                lines.push(Line::from(vec![Span::styled(
                    "  All licenses are compatible. No issues found.",
                    Style::default().fg(Color::Green),
                )]));
            }
        }

        let paragraph = Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::ALL)
                .title("Compatibility Report"),
        );
        f.render_widget(paragraph, chunks[1]);
    }
}
