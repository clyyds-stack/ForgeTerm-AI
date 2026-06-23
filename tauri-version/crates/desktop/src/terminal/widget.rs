use super::ssh::{SshEvent, SshInput, SshSession};
use egui::{Color32, FontId, Key, Modifiers, Pos2, Rect, Sense, Ui, Vec2};
use std::sync::mpsc;
use std::time::Duration;
use vt100::Parser;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GridPoint {
    row: u16,
    col: u16,
}

pub struct TerminalPanel {
    pub parser: Parser,
    pub input_buffer: String,
    pub output_buffer: String,
    pub connected: bool,
    pub status: String,
    pub host: String,
    pub username: String,
    _session: Option<SshSession>,
    input_tx: Option<mpsc::Sender<SshInput>>,
    event_rx: Option<mpsc::Receiver<SshEvent>>,
    submitted_line: Option<String>,
    rows: u16,
    cols: u16,
    screen_initialized: bool,
    selection_anchor: Option<GridPoint>,
    selection_focus: Option<GridPoint>,
}

pub struct TerminalRenderResult {
    pub submitted_line: Option<String>,
    pub selected_text: Option<String>,
    pub response: egui::Response,
}

impl Default for TerminalPanel {
    fn default() -> Self {
        let parser = Parser::new(24, 80, 0);
        Self {
            parser,
            input_buffer: String::new(),
            output_buffer: String::new(),
            connected: false,
            status: "未连接".into(),
            host: String::new(),
            username: String::new(),
            _session: None,
            input_tx: None,
            event_rx: None,
            submitted_line: None,
            rows: 24,
            cols: 80,
            screen_initialized: false,
            selection_anchor: None,
            selection_focus: None,
        }
    }
}

impl TerminalPanel {
    pub fn poll_events(&mut self, ctx: &egui::Context) -> bool {
        let mut connected_now = false;
        if let Some(rx) = &self.event_rx {
            while let Ok(event) = rx.try_recv() {
                match event {
                    SshEvent::Output(text) => {
                        self.output_buffer.push_str(&text);
                        if self.output_buffer.len() > 120_000 {
                            self.output_buffer
                                .drain(..self.output_buffer.len() - 80_000);
                        }
                        self.parser.process(text.as_bytes());
                        ctx.request_repaint();
                    }
                    SshEvent::Disconnected(msg) => {
                        self.connected = false;
                        self.status = msg.clone();
                        ctx.request_repaint();
                    }
                    SshEvent::Connected => {
                        self.connected = true;
                        connected_now = true;
                        self.status = "已连接".into();
                        if !self.screen_initialized {
                            self.parser = Parser::new(self.rows, self.cols, 0);
                            self.output_buffer.clear();
                            self.screen_initialized = true;
                        }
                        ctx.request_repaint();
                    }
                }
            }
        }
        connected_now
    }

    pub fn connect(&mut self, host: &str, port: u16, username: &str, password: &str) {
        self.status = "正在连接...".into();
        match SshSession::connect(host, port, username, password, self.cols, self.rows) {
            Ok((session, input_tx)) => {
                let mut session = session;
                self.event_rx = session.event_rx.take();
                self.input_tx = Some(input_tx);
                self._session = Some(session);
                self.host = host.to_string();
                self.username = username.to_string();
                self.screen_initialized = false;
            }
            Err(e) => self.status = format!("连接失败: {e}"),
        }
    }

    pub fn render_terminal_with_bottom_space(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        bottom_space: f32,
    ) -> TerminalRenderResult {
        let _ = self.poll_events(ctx);

        let font_id = FontId::new(13.0, egui::FontFamily::Proportional);
        let cell_width = 7.8;
        let cell_height = 17.0;
        let padding = Vec2::new(10.0, 8.0);
        let terminal_bounds = ui.max_rect();
        let terminal_height = (terminal_bounds.height() - bottom_space).max(1.0);
        let terminal_width = terminal_bounds.width().max(1.0);
        let cols = ((terminal_width - padding.x * 2.0) / cell_width)
            .floor()
            .clamp(20.0, 240.0) as u16;
        let rows = ((terminal_height - padding.y * 2.0) / cell_height)
            .floor()
            .clamp(6.0, 80.0) as u16;
        if rows != self.rows || cols != self.cols {
            self.rows = rows;
            self.cols = cols;
            self.rebuild_terminal_screen();
            self.resize_remote_pty(cols, rows);
            ctx.request_repaint();
        }

        let (terminal_rect, response) =
            ui.allocate_exact_size(Vec2::new(terminal_width, terminal_height), Sense::click_and_drag());
        if response.clicked() {
            response.request_focus();
            if !response.dragged() {
                self.selection_anchor = None;
                self.selection_focus = None;
            }
        }
        ui.painter()
            .rect_filled(terminal_rect, 0.0, Color32::from_rgb(8, 12, 18));

        let screen = self.parser.screen();
        let (scr_rows, scr_cols) = screen.size();
        let origin = Pos2::new(
            terminal_rect.min.x + padding.x,
            terminal_rect.min.y + padding.y,
        );
        if response.drag_started() {
            if let Some(point) = ctx
                .input(|input| input.pointer.interact_pos())
                .and_then(|pos| terminal_grid_point(pos, origin, cell_width, cell_height, scr_rows, scr_cols))
            {
                self.selection_anchor = Some(point);
                self.selection_focus = Some(point);
                response.request_focus();
            }
        }
        if response.dragged() {
            if let Some(point) = ctx
                .input(|input| input.pointer.interact_pos())
                .and_then(|pos| terminal_grid_point(pos, origin, cell_width, cell_height, scr_rows, scr_cols))
            {
                self.selection_focus = Some(point);
                ctx.request_repaint();
            }
        }
        for r in 0..scr_rows {
            let y = origin.y + r as f32 * cell_height;
            let mut c: u16 = 0;
            while c < scr_cols {
                if let Some(cell) = screen.cell(r, c) {
                    if cell.is_wide_continuation() {
                        c += 1;
                        continue;
                    }
                    let cell_rect = Rect::from_min_size(
                        Pos2::new(origin.x + c as f32 * cell_width, y),
                        Vec2::new(
                            if cell.is_wide() { cell_width * 2.0 } else { cell_width },
                            cell_height,
                        ),
                    );
                    if self.cell_selected(r, c) {
                        ui.painter().rect_filled(
                            cell_rect,
                            0.0,
                            Color32::from_rgba_unmultiplied(88, 166, 255, 72),
                        );
                    }
                    let inverse = cell.inverse();
                    let fg = if inverse {
                        background_color(cell.bgcolor()).unwrap_or(Color32::from_rgb(8, 12, 18))
                    } else {
                        foreground_color(cell.fgcolor())
                    };
                    let bg = if inverse {
                        Some(foreground_color(cell.fgcolor()))
                    } else {
                        background_color(cell.bgcolor())
                    };
                    if let Some(bg) = bg {
                        ui.painter().rect_filled(cell_rect, 0.0, bg);
                    }
                    if cell.has_contents() {
                        ui.painter().text(
                            cell_rect.min,
                            egui::Align2::LEFT_TOP,
                            cell.contents(),
                            if cell.bold() {
                                FontId::new(13.2, egui::FontFamily::Proportional)
                            } else {
                                font_id.clone()
                            },
                            fg,
                        );
                    }
                }
                c += 1;
            }
        }

        let show_caret = response.has_focus()
            && (ctx.input(|input| input.time * 2.0) as i64).rem_euclid(2) == 0;

        if self.connected && !screen.hide_cursor() {
            let (cursor_row, cursor_col) = screen.cursor_position();
            let cursor_rect = Rect::from_min_size(
                Pos2::new(
                    origin.x + cursor_col as f32 * cell_width,
                    origin.y + cursor_row as f32 * cell_height,
                ),
                Vec2::new(cell_width, cell_height),
            );
            if self.input_buffer.is_empty() {
                if show_caret {
                    paint_terminal_caret(ui, cursor_rect);
                }
            } else {
                ui.painter().text(
                    cursor_rect.min,
                    egui::Align2::LEFT_TOP,
                    &self.input_buffer,
                    font_id.clone(),
                    Color32::from_rgb(201, 209, 217),
                );
                let input_cols = terminal_display_width(&self.input_buffer) as f32;
                let cursor_x = cursor_rect.min.x + input_cols * cell_width;
                let cursor_after_input = Rect::from_min_size(
                    Pos2::new(cursor_x, cursor_rect.min.y),
                    Vec2::new(cell_width, cell_height),
                );
                if show_caret {
                    paint_terminal_caret(ui, cursor_after_input);
                }
            }
        }

        if show_caret && response.has_focus() && !self.connected && self.input_buffer.is_empty() {
            let caret = Rect::from_min_size(origin, Vec2::new(cell_width, cell_height));
            paint_terminal_caret(ui, caret);
        }
        if response.has_focus() {
            let ime_rect = terminal_ime_rect(
                terminal_rect,
                origin,
                cell_width,
                cell_height,
                if self.connected && !screen.hide_cursor() {
                    Some(screen.cursor_position())
                } else {
                    None
                },
                &self.input_buffer,
            );
            let to_global = ui
                .ctx()
                .layer_transform_to_global(ui.layer_id())
                .unwrap_or_default();
            ctx.output_mut(|output| {
                output.ime = Some(egui::output::IMEOutput {
                    rect: to_global * terminal_rect,
                    cursor_rect: to_global * ime_rect,
                });
            });
            if self.copy_terminal_selection(ctx) {
                ctx.request_repaint_after(Duration::from_millis(250));
                return TerminalRenderResult {
                    submitted_line: self.submitted_line.take(),
                    selected_text: self.selected_text(),
                    response,
                };
            }
            self.handle_terminal_input(ctx);
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        TerminalRenderResult {
            submitted_line: self.submitted_line.take(),
            selected_text: self.selected_text(),
            response,
        }
    }

    fn copy_terminal_selection(&self, ctx: &egui::Context) -> bool {
        let should_copy = ctx.input(|input| {
            let shortcut = input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        key: Key::C,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.ctrl && modifiers.shift
                )
            });
            shortcut || input.events.iter().any(|event| matches!(event, egui::Event::Copy))
        });
        if !should_copy {
            return false;
        }
        let text = self.selected_text().unwrap_or_else(|| self.visible_text());
        if !text.is_empty() {
            ctx.copy_text(text);
        }
        true
    }

    fn handle_terminal_input(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.submit_line();
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace)) {
            self.input_buffer.pop();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::L)) {
            self.clear_visible_screen();
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::U)) {
            self.input_buffer.clear();
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::W)) {
            pop_last_input_word(&mut self.input_buffer);
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::C)) {
            self.send_raw("");
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::D)) {
            self.send_raw("");
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.input_buffer.clear();
        }

        let events = ctx.input(|input| input.events.clone());
        for event in events {
            match event {
                egui::Event::Text(text) => {
                    if !text.chars().any(|character| character.is_control()) {
                        self.input_buffer.push_str(&text);
                    }
                }
                egui::Event::Ime(egui::ImeEvent::Commit(text)) => {
                    if !text.chars().any(|character| character.is_control()) {
                        self.input_buffer.push_str(&text);
                    }
                }
                egui::Event::Paste(text) => {
                    self.input_buffer.push_str(&text.replace(['\r', '\n'], " "));
                }
                _ => {}
            }
        }
    }

    fn submit_line(&mut self) {
        let cmd = std::mem::take(&mut self.input_buffer);
        self.submitted_line = Some(cmd);
    }

    fn send_raw(&self, text: &str) {
        if let Some(tx) = &self.input_tx {
            let _ = tx.send(SshInput::Data(text.to_string()));
        }
    }

    pub fn send_command(&self, command: &str) {
        if let Some(tx) = &self.input_tx {
            let _ = tx.send(SshInput::Data(format!("{command}\r")));
        }
    }

    fn cell_selected(&self, row: u16, col: u16) -> bool {
        let Some(anchor) = self.selection_anchor else {
            return false;
        };
        let Some(focus) = self.selection_focus else {
            return false;
        };
        let (start, end) = ordered_points(anchor, focus);
        point_index(GridPoint { row, col }) >= point_index(start)
            && point_index(GridPoint { row, col }) <= point_index(end)
    }

    pub fn selected_text(&self) -> Option<String> {
        let anchor = self.selection_anchor?;
        let focus = self.selection_focus?;
        if anchor == focus {
            return None;
        }
        let (start, end) = ordered_points(anchor, focus);
        let text = self.screen_text_range(start, end);
        (!text.is_empty()).then_some(text)
    }

    fn visible_text(&self) -> String {
        let screen = self.parser.screen();
        let (rows, cols) = screen.size();
        if rows == 0 || cols == 0 {
            return String::new();
        }
        self.screen_text_range(
            GridPoint { row: 0, col: 0 },
            GridPoint {
                row: rows.saturating_sub(1),
                col: cols.saturating_sub(1),
            },
        )
    }

    fn screen_text_range(&self, start: GridPoint, end: GridPoint) -> String {
        let screen = self.parser.screen();
        let (rows, cols) = screen.size();
        let mut lines = Vec::new();
        for row in start.row..=end.row.min(rows.saturating_sub(1)) {
            let start_col = if row == start.row { start.col } else { 0 };
            let end_col = if row == end.row {
                end.col.min(cols.saturating_sub(1))
            } else {
                cols.saturating_sub(1)
            };
            let mut line = String::new();
            for col in start_col..=end_col {
                if let Some(cell) = screen.cell(row, col) {
                    if cell.is_wide_continuation() {
                        continue;
                    }
                    if cell.has_contents() {
                        line.push_str(&cell.contents());
                    } else {
                        line.push(' ');
                    }
                }
            }
            lines.push(line.trim_end().to_string());
        }
        lines.join("\n").trim_end().to_string()
    }

    fn resize_remote_pty(&self, cols: u16, rows: u16) {
        if self.connected {
            if let Some(tx) = &self.input_tx {
                let _ = tx.send(SshInput::Resize { cols, rows });
            }
        }
    }

    fn rebuild_terminal_screen(&mut self) {
        self.parser = Parser::new(self.rows, self.cols, 0);
        if !self.output_buffer.is_empty() {
            self.parser.process(self.output_buffer.as_bytes());
        }
    }

    fn clear_visible_screen(&mut self) {
        self.parser = Parser::new(self.rows, self.cols, 0);
        self.output_buffer.clear();
        self.screen_initialized = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
        self._session = None;
        self.input_tx = None;
        self.event_rx = None;
        self.status = "已断开".into();
        self.screen_initialized = false;
    }

    pub fn disconnect_and_clear(&mut self) {
        self.disconnect();
        self.parser = Parser::new(self.rows, self.cols, 0);
        self.output_buffer.clear();
        self.input_buffer.clear();
        self.submitted_line = None;
    }

    pub fn term_cols(&self) -> u16 {
        self.cols
    }
    pub fn term_rows(&self) -> u16 {
        self.rows
    }
}

fn pop_last_input_word(input: &mut String) {
    while input.ends_with(char::is_whitespace) {
        input.pop();
    }
    while input
        .chars()
        .last()
        .is_some_and(|character| !character.is_whitespace())
    {
        input.pop();
    }
}

fn foreground_color(color: vt100::Color) -> Color32 {
    match color {
        vt100::Color::Default => Color32::from_rgb(201, 209, 217),
        other => ansi_color(other),
    }
}

fn background_color(color: vt100::Color) -> Option<Color32> {
    match color {
        vt100::Color::Default => None,
        other => Some(ansi_color(other)),
    }
}

fn paint_terminal_caret(ui: &Ui, rect: Rect) {
    let x = rect.min.x + 1.0;
    ui.painter().line_segment(
        [
            Pos2::new(x, rect.min.y + 2.0),
            Pos2::new(x, rect.max.y - 2.0),
        ],
        egui::Stroke::new(1.5, Color32::from_rgb(201, 209, 217)),
    );
}

fn terminal_display_width(text: &str) -> usize {
    text.chars()
        .map(|character| {
            if character_width_is_wide(character) {
                2
            } else {
                1
            }
        })
        .sum()
}

fn character_width_is_wide(character: char) -> bool {
    matches!(
        character as u32,
        0x1100..=0x115F
            | 0x2329..=0x232A
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
    )
}

fn terminal_grid_point(
    pos: Pos2,
    origin: Pos2,
    cell_width: f32,
    cell_height: f32,
    rows: u16,
    cols: u16,
) -> Option<GridPoint> {
    if pos.x < origin.x || pos.y < origin.y {
        return None;
    }
    let col = ((pos.x - origin.x) / cell_width).floor() as u16;
    let row = ((pos.y - origin.y) / cell_height).floor() as u16;
    if row < rows && col < cols {
        Some(GridPoint { row, col })
    } else {
        None
    }
}

fn terminal_ime_rect(
    terminal_rect: Rect,
    origin: Pos2,
    cell_width: f32,
    cell_height: f32,
    cursor: Option<(u16, u16)>,
    input_buffer: &str,
) -> Rect {
    let cursor_pos = if let Some((row, col)) = cursor {
        let input_cols = terminal_display_width(input_buffer) as f32;
        Pos2::new(
            origin.x + (col as f32 + input_cols) * cell_width,
            origin.y + row as f32 * cell_height,
        )
    } else {
        origin
    };
    let min = Pos2::new(
        cursor_pos.x.clamp(terminal_rect.left(), terminal_rect.right() - cell_width),
        cursor_pos.y.clamp(terminal_rect.top(), terminal_rect.bottom() - cell_height),
    );
    Rect::from_min_size(min, Vec2::new(cell_width, cell_height))
}

fn ordered_points(a: GridPoint, b: GridPoint) -> (GridPoint, GridPoint) {
    if point_index(a) <= point_index(b) {
        (a, b)
    } else {
        (b, a)
    }
}

fn point_index(point: GridPoint) -> u32 {
    point.row as u32 * 1024 + point.col as u32
}

fn ansi_color(color: vt100::Color) -> Color32 {
    match color {
        vt100::Color::Default => Color32::from_rgb(201, 209, 217),
        vt100::Color::Idx(i) => {
            let pals = [
                (0, 0, 0),
                (128, 0, 0),
                (0, 128, 0),
                (128, 128, 0),
                (0, 0, 128),
                (128, 0, 128),
                (0, 128, 128),
                (192, 192, 192),
                (128, 128, 128),
                (255, 0, 0),
                (0, 255, 0),
                (255, 255, 0),
                (0, 0, 255),
                (255, 0, 255),
                (0, 255, 255),
                (255, 255, 255),
            ];
            let (r, g, b) = pals.get(i as usize).copied().unwrap_or((255, 255, 255));
            Color32::from_rgb(r, g, b)
        }
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::ssh::SshInput;

    #[test]
    fn send_command_sends_single_pty_enter() {
        let (tx, rx) = mpsc::channel();
        let mut terminal = TerminalPanel::default();
        terminal.input_tx = Some(tx);

        terminal.send_command("ls");

        match rx.try_recv().expect("command should be sent") {
            SshInput::Data(text) => assert_eq!(text, "ls\r"),
            SshInput::Resize { .. } => panic!("expected command data"),
        }
    }

    #[test]
    fn ctrl_w_helper_removes_last_input_word() {
        let mut input = "docker logs nginx ".to_string();

        pop_last_input_word(&mut input);

        assert_eq!(input, "docker logs ");
    }
}
