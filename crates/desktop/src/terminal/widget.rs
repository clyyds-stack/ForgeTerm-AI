use super::ssh::{SshEvent, SshInput, SshSession};
use egui::{Color32, FontId, Key, Modifiers, Pos2, Rect, Sense, TextEdit, Ui, Vec2};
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
    pub selection_tip_pos: Option<Pos2>,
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
                    SshEvent::Status(message) => {
                        self.status = message;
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
        self.clear_for_new_connection();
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

    fn clear_for_new_connection(&mut self) {
        self.parser = Parser::new(self.rows, self.cols, 0);
        self.output_buffer.clear();
        self.input_buffer.clear();
        self.selection_anchor = None;
        self.selection_focus = None;
        self.screen_initialized = false;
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

        let (terminal_rect, response) = ui.allocate_exact_size(
            Vec2::new(terminal_width, terminal_height),
            Sense::click_and_drag(),
        );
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
                .and_then(|pos| {
                    terminal_grid_point(pos, origin, cell_width, cell_height, scr_rows, scr_cols)
                })
            {
                self.selection_anchor = Some(point);
                self.selection_focus = Some(point);
                response.request_focus();
            }
        }
        if response.dragged() {
            if let Some(point) = ctx
                .input(|input| input.pointer.interact_pos())
                .and_then(|pos| {
                    terminal_grid_point(pos, origin, cell_width, cell_height, scr_rows, scr_cols)
                })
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
                            if cell.is_wide() {
                                cell_width * 2.0
                            } else {
                                cell_width
                            },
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

        let input_origin = if self.connected && !screen.hide_cursor() {
            let (cursor_row, cursor_col) = screen.cursor_position();
            Pos2::new(
                origin.x + cursor_col as f32 * cell_width,
                origin.y + cursor_row as f32 * cell_height,
            )
        } else {
            origin
        };
        let input_width = (terminal_rect.max.x - input_origin.x - padding.x)
            .clamp(cell_width.max(12.0), terminal_width.max(1.0));
        let input_rect =
            Rect::from_min_size(input_origin, Vec2::new(input_width, cell_height + 3.0));
        let input_id = ui.id().with("terminal_text_input");
        let enter_pressed = terminal_enter_pressed(ui);
        let mut input_response = None;
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(input_rect), |ui| {
            let edit = TextEdit::singleline(&mut self.input_buffer)
                .id(input_id)
                .font(font_id.clone())
                .text_color(Color32::from_rgb(201, 209, 217))
                .desired_width(input_width)
                .frame(false)
                .clip_text(false);
            input_response = Some(ui.add_sized(Vec2::new(input_width, cell_height + 3.0), edit));
        });
        let input_response = input_response.expect("terminal input response should exist");
        if response.clicked() {
            input_response.request_focus();
        }
        if !self.input_buffer.is_empty()
            && should_submit_terminal_input(
                enter_pressed,
                input_response.has_focus(),
                input_response.lost_focus(),
                response.has_focus(),
            )
        {
            self.submit_line();
            ctx.request_repaint_after(Duration::from_millis(250));
            return TerminalRenderResult {
                submitted_line: self.submitted_line.take(),
                selected_text: self.selected_text(),
                selection_tip_pos: self.selection_tip_pos(origin, cell_width, cell_height),
                response,
            };
        }
        if (input_response.has_focus() || response.has_focus())
            && self.input_buffer.is_empty()
            && self.forward_terminal_input_events(ctx)
        {
            ctx.request_repaint_after(Duration::from_millis(120));
            return TerminalRenderResult {
                submitted_line: self.submitted_line.take(),
                selected_text: self.selected_text(),
                selection_tip_pos: self.selection_tip_pos(origin, cell_width, cell_height),
                response,
            };
        }
        if should_submit_terminal_input(
            enter_pressed,
            input_response.has_focus(),
            input_response.lost_focus(),
            response.has_focus(),
        ) {
            self.submit_line();
            ctx.request_repaint_after(Duration::from_millis(250));
            return TerminalRenderResult {
                submitted_line: self.submitted_line.take(),
                selected_text: self.selected_text(),
                selection_tip_pos: self.selection_tip_pos(origin, cell_width, cell_height),
                response,
            };
        }
        if input_response.has_focus() || response.has_focus() {
            if self.copy_terminal_selection(ctx) {
                ctx.request_repaint_after(Duration::from_millis(250));
                return TerminalRenderResult {
                    submitted_line: self.submitted_line.take(),
                    selected_text: self.selected_text(),
                    selection_tip_pos: self.selection_tip_pos(origin, cell_width, cell_height),
                    response,
                };
            }
            self.handle_terminal_shortcuts(ctx);
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        TerminalRenderResult {
            submitted_line: self.submitted_line.take(),
            selected_text: self.selected_text(),
            selection_tip_pos: self.selection_tip_pos(origin, cell_width, cell_height),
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
            shortcut
                || input
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::Copy))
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

    fn handle_terminal_shortcuts(&mut self, ctx: &egui::Context) {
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
    }

    fn forward_terminal_input_events(&mut self, ctx: &egui::Context) -> bool {
        if !self.connected {
            return false;
        }
        let mut forwarded = false;
        ctx.input_mut(|input| {
            let has_text_space = input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::Text(text) if text == " "));
            for event in &input.events {
                match event {
                    egui::Event::Text(text) if !text.is_empty() => {
                        self.send_raw(text);
                        forwarded = true;
                    }
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        if *key == Key::Space && has_text_space {
                            continue;
                        }
                        let sequence = terminal_control_key_sequence(*key, *modifiers);
                        if let Some(sequence) = sequence {
                            self.send_raw(sequence);
                            forwarded = true;
                        }
                    }
                    _ => {}
                }
            }
        });
        forwarded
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

    pub fn visible_output_text(&self) -> String {
        self.visible_text()
    }

    fn selection_tip_pos(&self, origin: Pos2, cell_width: f32, cell_height: f32) -> Option<Pos2> {
        let anchor = self.selection_anchor?;
        let focus = self.selection_focus?;
        if anchor == focus {
            return None;
        }
        let (_, end) = ordered_points(anchor, focus);
        Some(Pos2::new(
            origin.x + (end.col as f32 + 1.0) * cell_width,
            origin.y + (end.row as f32 + 1.0) * cell_height,
        ))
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

fn terminal_enter_pressed(ui: &Ui) -> bool {
    ui.input(|input| input.events.iter().any(is_plain_enter_event))
}

fn terminal_control_key_sequence(key: Key, modifiers: Modifiers) -> Option<&'static str> {
    if modifiers.ctrl || modifiers.alt || modifiers.mac_cmd || modifiers.command {
        return None;
    }
    match key {
        Key::ArrowUp => Some("\x1b[A"),
        Key::ArrowDown => Some("\x1b[B"),
        Key::ArrowRight => Some("\x1b[C"),
        Key::ArrowLeft => Some("\x1b[D"),
        Key::Tab => {
            if modifiers.shift {
                Some("\x1b[Z")
            } else {
                Some("\t")
            }
        }
        Key::Space => Some(" "),
        Key::Enter => Some("\r"),
        Key::Escape => Some("\x1b"),
        Key::Home => Some("\x1b[H"),
        Key::End => Some("\x1b[F"),
        Key::PageUp => Some("\x1b[5~"),
        Key::PageDown => Some("\x1b[6~"),
        Key::Backspace => Some("\x7f"),
        Key::Delete => Some("\x1b[3~"),
        _ => None,
    }
}

fn should_submit_terminal_input(
    enter_pressed: bool,
    input_has_focus: bool,
    input_lost_focus: bool,
    terminal_has_focus: bool,
) -> bool {
    enter_pressed && (input_has_focus || input_lost_focus || terminal_has_focus)
}

fn is_plain_enter_event(event: &egui::Event) -> bool {
    matches!(
        event,
        egui::Event::Key {
            key: Key::Enter,
            pressed: true,
            modifiers,
            ..
        } if modifiers.is_none()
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
        let terminal = TerminalPanel {
            input_tx: Some(tx),
            ..Default::default()
        };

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

    #[test]
    fn terminal_enter_event_detection_requires_plain_enter() {
        let plain = egui::Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let ctrl = egui::Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::CTRL,
        };

        assert!(is_plain_enter_event(&plain));
        assert!(!is_plain_enter_event(&ctrl));
    }

    #[test]
    fn terminal_control_keys_map_to_pty_sequences() {
        assert_eq!(
            terminal_control_key_sequence(Key::ArrowDown, Modifiers::NONE),
            Some("\x1b[B")
        );
        assert_eq!(
            terminal_control_key_sequence(Key::Tab, Modifiers::NONE),
            Some("\t")
        );
        assert_eq!(
            terminal_control_key_sequence(Key::Enter, Modifiers::NONE),
            Some("\r")
        );
        assert_eq!(
            terminal_control_key_sequence(Key::Space, Modifiers::NONE),
            Some(" ")
        );
        assert_eq!(
            terminal_control_key_sequence(Key::Tab, Modifiers::CTRL),
            None
        );
    }

    #[test]
    fn enter_submits_when_text_edit_lost_focus() {
        assert!(should_submit_terminal_input(true, false, true, false));
        assert!(should_submit_terminal_input(true, true, false, false));
        assert!(!should_submit_terminal_input(false, true, true, true));
        assert!(!should_submit_terminal_input(true, false, false, false));
    }

    #[test]
    fn new_connection_clears_previous_terminal_content() {
        let mut terminal = TerminalPanel {
            output_buffer: "old output".to_string(),
            input_buffer: "old input".to_string(),
            screen_initialized: true,
            selection_anchor: Some(GridPoint { row: 0, col: 0 }),
            selection_focus: Some(GridPoint { row: 0, col: 2 }),
            ..Default::default()
        };

        terminal.clear_for_new_connection();

        assert!(terminal.output_buffer.is_empty());
        assert!(terminal.input_buffer.is_empty());
        assert!(!terminal.screen_initialized);
        assert!(terminal.selection_anchor.is_none());
        assert!(terminal.selection_focus.is_none());
    }
}
