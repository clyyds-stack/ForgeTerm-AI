#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod backend;
mod file_manager;
mod remote_files;
mod remote_status;
mod terminal;
mod tunnel;
mod workspace;

use backend::{DesktopBackend, FileManagerState};
use eframe::egui::{
    self, Align, Align2, Area, Button, CentralPanel, Color32, Context, FontData, FontDefinitions,
    FontFamily, FontId, Frame, Grid, Layout, Margin, Order, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, TextEdit, TextFormat, TopBottomPanel, Ui, UiBuilder, Vec2, ViewportCommand,
};
use egui::text::LayoutJob;
use remote_files::FileTransferDirection;

const DEFAULT_FILE_PANEL_HEIGHT: f32 = 230.0;
const FILE_TABLE_MIN_WIDTHS: [f32; 6] = [120.0, 64.0, 64.0, 76.0, 76.0, 104.0];

#[derive(Clone)]
struct FileTableColumns {
    widths: [f32; 6],
    initialized: bool,
}

impl Default for FileTableColumns {
    fn default() -> Self {
        Self {
            widths: [220.0, 90.0, 90.0, 110.0, 110.0, 160.0],
            initialized: false,
        }
    }
}

impl FileTableColumns {
    fn fit_to_width(&mut self, width: f32) {
        if !self.initialized {
            self.widths = [
                (width * 0.28).max(FILE_TABLE_MIN_WIDTHS[0]),
                (width * 0.12).max(FILE_TABLE_MIN_WIDTHS[1]),
                (width * 0.12).max(FILE_TABLE_MIN_WIDTHS[2]),
                (width * 0.14).max(FILE_TABLE_MIN_WIDTHS[3]),
                (width * 0.14).max(FILE_TABLE_MIN_WIDTHS[4]),
                (width * 0.20).max(FILE_TABLE_MIN_WIDTHS[5]),
            ];
            self.initialized = true;
        }
        let min_total = FILE_TABLE_MIN_WIDTHS.iter().sum::<f32>();
        let target = width.max(min_total);
        let current = self.widths.iter().sum::<f32>();
        if current <= 0.0 {
            return;
        }
        let delta = target - current;
        self.widths[5] = (self.widths[5] + delta).max(FILE_TABLE_MIN_WIDTHS[5]);
    }

    fn drag_splitter(&mut self, index: usize, delta: f32) {
        if index + 1 >= self.widths.len() {
            return;
        }
        let left_min = FILE_TABLE_MIN_WIDTHS[index];
        let right_min = FILE_TABLE_MIN_WIDTHS[index + 1];
        let max_left_delta = self.widths[index + 1] - right_min;
        let min_left_delta = left_min - self.widths[index];
        let delta = delta.clamp(min_left_delta, max_left_delta);
        self.widths[index] += delta;
        self.widths[index + 1] -= delta;
    }
}

#[derive(Clone)]
struct FileContextMenuState {
    pos: Pos2,
    entry: remote_files::RemoteFileEntry,
}

#[derive(Clone)]
struct TerminalContextMenuState {
    pos: Pos2,
    selected_text: Option<String>,
    explanation_anchor: Option<Pos2>,
}

pub struct TokyoNight;

impl TokyoNight {
    pub const BG: Color32 = Color32::from_rgb(13, 17, 23);
    pub const BG_DARK: Color32 = Color32::from_rgb(13, 17, 23);
    pub const SURFACE0: Color32 = Color32::from_rgb(22, 27, 34);
    pub const SURFACE1: Color32 = Color32::from_rgb(22, 27, 34);
    pub const SURFACE2: Color32 = Color32::from_rgb(33, 38, 45);
    pub const ELEVATED: Color32 = Color32::from_rgb(28, 33, 40);
    pub const INPUT: Color32 = Color32::from_rgb(13, 17, 23);
    pub const BG_HL: Color32 = Color32::from_rgb(28, 33, 40);
    pub const ACTIVE: Color32 = Color32::from_rgb(41, 46, 54);
    pub const LINE: Color32 = Color32::from_rgb(48, 54, 61);
    pub const LINE_HOVER: Color32 = Color32::from_rgb(72, 79, 88);
    pub const FG: Color32 = Color32::from_rgb(201, 209, 217);
    pub const FG_STRONG: Color32 = Color32::from_rgb(243, 246, 255);
    pub const COMMENT: Color32 = Color32::from_rgb(139, 148, 158);
    pub const MUTED: Color32 = Color32::from_rgb(110, 118, 129);
    pub const RED: Color32 = Color32::from_rgb(248, 81, 73);
    pub const GREEN: Color32 = Color32::from_rgb(63, 185, 80);
    pub const YELLOW: Color32 = Color32::from_rgb(210, 153, 34);
    pub const BLUE: Color32 = Color32::from_rgb(88, 166, 255);
    pub const CYAN: Color32 = Color32::from_rgb(121, 192, 255);
}

pub struct FileManagerLight;

impl FileManagerLight {
    pub const BG: Color32 = Color32::from_rgb(13, 17, 23);
    pub const TREE_BG: Color32 = Color32::from_rgb(18, 23, 31);
    pub const TOOLBAR: Color32 = Color32::from_rgb(18, 23, 31);
    pub const HEADER: Color32 = Color32::from_rgb(21, 27, 36);
    pub const ROW_ALT: Color32 = Color32::from_rgb(15, 20, 29);
    pub const ROW_HOVER: Color32 = Color32::from_rgb(24, 30, 40);
    pub const ROW_SELECTED: Color32 = Color32::from_rgb(20, 29, 43);
    pub const BORDER: Color32 = Color32::from_rgb(38, 45, 57);
    pub const SPLITTER: Color32 = Color32::from_rgb(36, 43, 54);
    pub const TEXT: Color32 = Color32::from_rgb(201, 209, 217);
    pub const MUTED: Color32 = Color32::from_rgb(139, 148, 158);
    pub const ICON: Color32 = Color32::from_rgb(139, 148, 158);
}

pub struct App {
    backend: DesktopBackend,
    maximized: bool,
    ai_settings_pos: Option<Pos2>,
    server_sheet_pos: Option<Pos2>,
    tunnel_pos: Option<Pos2>,
    file_editor_pos: Option<Pos2>,
    error_dialog_pos: Option<Pos2>,
    ai_explanation_anchor: Option<Pos2>,
    ai_explanation_dismissed: bool,
    file_panel_height: f32,
    file_table_columns: FileTableColumns,
    terminal_context_menu: Option<TerminalContextMenuState>,
    file_context_menu: Option<FileContextMenuState>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        apply_tokyo_theme(&cc.egui_ctx);
        let mut app = Self {
            backend: DesktopBackend::new(),
            maximized: false,
            ai_settings_pos: None,
            server_sheet_pos: None,
            tunnel_pos: None,
            file_editor_pos: None,
            error_dialog_pos: None,
            ai_explanation_anchor: None,
            ai_explanation_dismissed: false,
            file_panel_height: DEFAULT_FILE_PANEL_HEIGHT,
            file_table_columns: FileTableColumns::default(),
            terminal_context_menu: None,
            file_context_menu: None,
        };
        app.sync_workspaces();
        app
    }

    fn connection_color(&self) -> Color32 {
        if self
            .current_terminal()
            .is_some_and(|terminal| terminal.connected)
        {
            TokyoNight::GREEN
        } else {
            TokyoNight::COMMENT
        }
    }

    fn active_server_count(&self) -> usize {
        self.backend
            .workspaces
            .iter()
            .filter(|workspace| workspace.sessions.iter().any(|terminal| terminal.connected))
            .count()
    }

    fn sync_workspaces(&mut self) {
        self.backend.sync_server_state();
    }

    fn terminal_for_server(&self, server_index: usize) -> Option<&terminal::widget::TerminalPanel> {
        self.backend
            .workspaces
            .get(server_index)
            .and_then(|workspace| workspace.selected_terminal())
    }

    fn terminal_for_server_mut(
        &mut self,
        server_index: usize,
    ) -> Option<&mut terminal::widget::TerminalPanel> {
        self.backend
            .workspaces
            .get_mut(server_index)
            .and_then(|workspace| workspace.selected_terminal_mut())
    }

    fn current_terminal(&self) -> Option<&terminal::widget::TerminalPanel> {
        self.backend
            .selected_server
            .and_then(|index| self.terminal_for_server(index))
    }

    fn current_terminal_mut(&mut self) -> Option<&mut terminal::widget::TerminalPanel> {
        let index = self.backend.selected_server?;
        self.terminal_for_server_mut(index)
    }

    fn file_state(&self) -> Option<&FileManagerState> {
        self.backend.current_file_state()
    }

    fn file_state_mut(&mut self) -> Option<&mut FileManagerState> {
        self.backend.current_file_state_mut()
    }

    fn new_terminal_session(&mut self) {
        self.backend.create_and_connect_session();
    }

    fn close_terminal_session(&mut self, server_index: usize, session_index: usize) {
        self.backend
            .close_terminal_session(server_index, session_index);
    }

    fn handle_terminal_submission(&mut self, input: String) {
        let input = input.trim().to_string();
        if input.is_empty() {
            return;
        }
        if backend::is_ai_request(&input) {
            if self.backend.ai_busy {
                self.backend.status_message = "AI 正在处理".to_string();
                return;
            }
            if !self.backend.ai_configured {
                self.backend.status_message = "请先配置 AI".to_string();
                self.backend.error_dialog = Some("请先配置 AI 后再使用中文执行命令。".to_string());
                return;
            }
            let context = self.ai_command_context();
            self.backend.start_ai_suggestion(input, context);
            return;
        }
        let Some(terminal) = self.current_terminal() else {
            self.backend.status_message = "未连接".to_string();
            return;
        };
        if !terminal.connected {
            self.backend.status_message = "未连接".to_string();
            return;
        }
        terminal.send_command(&input);
        self.backend.status_message = "状态已更新".to_string();
    }

    fn ai_command_context(&self) -> String {
        self.backend.build_ai_command_context(
            self.current_terminal()
                .map(|terminal| terminal.visible_output_text())
                .unwrap_or_default(),
        )
    }

    fn render_title_bar(&mut self, ctx: &Context) {
        let current_connected = self
            .current_terminal()
            .is_some_and(|terminal| terminal.connected);
        TopBottomPanel::top("native_title_bar")
            .exact_height(36.0)
            .frame(
                Frame::NONE
                    .fill(TokyoNight::SURFACE0)
                    .stroke(Stroke::new(1.0, TokyoNight::LINE)),
            )
            .show(ctx, |ui| {
                let drag_rect = ui.max_rect();
                let drag_response =
                    ui.interact(drag_rect, ui.id().with("drag"), Sense::click_and_drag());
                if drag_response.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                ui.horizontal_centered(|ui| {
                    ui.add_space(8.0);
                    ui.horizontal_centered(|ui| {
                        ui.label(
                            RichText::new(">_")
                                .size(14.0)
                                .color(TokyoNight::BLUE)
                                .monospace()
                                .strong(),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("ForgeTerm AI")
                                .size(13.0)
                                .color(TokyoNight::FG_STRONG)
                                .monospace()
                                .strong(),
                        );
                    });
                    ui.add_space(10.0);
                    ui.label(RichText::new("o").size(10.0).color(self.connection_color()));
                    ui.label(
                        RichText::new("SSH")
                            .size(12.0)
                            .color(TokyoNight::FG_STRONG)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(if current_connected {
                            "已连接"
                        } else {
                            "未连接"
                        })
                        .size(12.0)
                        .color(TokyoNight::FG_STRONG)
                        .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if window_button(ui, "x", "关闭").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        if window_button(ui, "[]", "最大化/还原").clicked() {
                            self.maximized = !self.maximized;
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(self.maximized));
                        }
                        if window_button(ui, "-", "最小化").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }
                        ui.add_space(8.0);
                        if current_connected && icon_button(ui, "X", "断开 SSH").clicked() {
                            if let Some(terminal) = self.current_terminal_mut() {
                                terminal.disconnect();
                            }
                        }
                        self.render_transfer_progress(ui);
                    });
                });
            });
    }
    fn render_transfer_progress(&mut self, ui: &mut Ui) {
        let Some(progress) = self.backend.current_transfer_progress() else {
            return;
        };

        ui.add_space(10.0);
        let direction = match progress.direction {
            FileTransferDirection::Upload => "上传",
            FileTransferDirection::Download => "下载",
        };
        let ratio = progress.ratio();
        let percent = ratio
            .map(|value| format!("{:.0}%", value * 100.0))
            .unwrap_or_else(|| "--".to_string());
        let label = if progress.file_name.is_empty() {
            format!("{direction} {percent}")
        } else {
            format!(
                "{direction} {} {percent}",
                compact_transfer_name(&progress.file_name)
            )
        };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(210.0, 18.0), Sense::hover());
        let stroke = if progress.failed {
            Stroke::new(1.0, TokyoNight::RED)
        } else {
            Stroke::new(1.0, TokyoNight::LINE)
        };
        ui.painter()
            .rect_filled(rect, 3.0, Color32::from_rgb(12, 17, 24));
        ui.painter()
            .rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Inside);
        if let Some(value) = ratio {
            let fill_width = rect.width() * value.clamp(0.0, 1.0);
            let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_width, rect.height()));
            let color = if progress.failed {
                TokyoNight::RED
            } else if progress.finished {
                TokyoNight::GREEN
            } else {
                TokyoNight::BLUE
            };
            ui.painter()
                .rect_filled(fill_rect, 3.0, color.gamma_multiply(0.42));
        }
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::new(10.5, FontFamily::Proportional),
            TokyoNight::FG,
        );
    }
    fn render_shell(&mut self, ctx: &Context) {
        self.sync_workspaces();
        CentralPanel::default()
            .frame(Frame::NONE.fill(TokyoNight::BG))
            .show(ctx, |ui| {
                let shell_rect = ui.max_rect();
                let sidebar_width = 260.0_f32.min(shell_rect.width().max(0.0));
                let sidebar_rect = Rect::from_min_size(
                    shell_rect.min,
                    Vec2::new(sidebar_width, shell_rect.height().max(0.0)),
                );
                let workspace_rect = Rect::from_min_max(
                    egui::pos2(shell_rect.min.x + sidebar_width, shell_rect.min.y),
                    shell_rect.max,
                );

                ui.allocate_new_ui(UiBuilder::new().max_rect(sidebar_rect), |ui| {
                    self.render_sidebar(ui);
                });
                if workspace_rect.width() > 1.0 && workspace_rect.height() > 1.0 {
                    ui.allocate_new_ui(UiBuilder::new().max_rect(workspace_rect), |ui| {
                        self.render_workspace(ui, ctx);
                    });
                }
            });
    }

    fn render_sidebar(&mut self, ui: &mut Ui) {
        Frame::NONE
            .fill(TokyoNight::SURFACE1)
            .stroke(Stroke::new(1.0, TokyoNight::LINE))
            .inner_margin(Margin {
                left: 12,
                right: 12,
                top: 9,
                bottom: 0,
            })
            .show(ui, |ui| {
                let sidebar_rect = ui.max_rect();
                let actions_height = 116.0_f32;
                let selected_index = self.backend.selected_server;
                let status_has_metrics = selected_index
                    .and_then(|index| {
                        let connected = self
                            .terminal_for_server(index)
                            .is_some_and(|terminal| terminal.connected);
                        connected
                            .then(|| self.backend.workspaces.get(index))
                            .flatten()
                            .and_then(|workspace| workspace.metrics.as_ref())
                    })
                    .is_some();
                let status_actions_gap = 12.0;
                let server_status_height = if status_has_metrics { 218.0 } else { 96.0 };
                let reserved_bottom = actions_height + server_status_height + status_actions_gap;
                let top_rect = Rect::from_min_max(
                    sidebar_rect.min,
                    egui::pos2(
                        sidebar_rect.max.x,
                        (sidebar_rect.max.y - reserved_bottom).max(sidebar_rect.min.y + 80.0),
                    ),
                );
                let status_rect = Rect::from_min_max(
                    egui::pos2(
                        sidebar_rect.min.x,
                        sidebar_rect.max.y
                            - actions_height
                            - server_status_height
                            - status_actions_gap,
                    ),
                    egui::pos2(
                        sidebar_rect.max.x,
                        sidebar_rect.max.y - actions_height - status_actions_gap,
                    ),
                );
                let actions_rect = Rect::from_min_max(
                    egui::pos2(sidebar_rect.min.x, sidebar_rect.max.y - actions_height),
                    sidebar_rect.max,
                );

                ui.allocate_new_ui(UiBuilder::new().max_rect(top_rect), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("服务器")
                                .size(13.0)
                                .color(TokyoNight::FG_STRONG)
                                .strong(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if add_server_button(ui).clicked() {
                                self.backend.open_server_form();
                            }
                        });
                    });
                    ui.label(
                        RichText::new(format!(
                            "{} 台服务器 | {} 台在线",
                            self.backend.servers.len(),
                            self.active_server_count()
                        ))
                        .size(11.0)
                        .color(TokyoNight::COMMENT),
                    );
                    ui.add_space(6.0);
                    self.render_server_list(ui);
                });
                ui.allocate_new_ui(UiBuilder::new().max_rect(status_rect), |ui| {
                    self.render_sidebar_server_status(ui);
                });
                ui.allocate_new_ui(UiBuilder::new().max_rect(actions_rect), |ui| {
                    self.render_sidebar_actions(ui);
                });
            });
    }

    fn render_server_list(&mut self, ui: &mut Ui) {
        let servers = self.backend.filtered_servers();
        Frame::NONE
            .fill(Color32::from_rgb(17, 22, 33))
            .stroke(Stroke::new(1.0, Color32::from_rgb(35, 43, 55)))
            .corner_radius(4.0)
            .inner_margin(Margin::symmetric(8, 8))
            .show(ui, |ui| {
                ui.set_min_height(160.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("服务器列表")
                            .size(12.0)
                            .color(TokyoNight::FG_STRONG)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{}", servers.len()))
                                .size(10.5)
                                .color(TokyoNight::COMMENT),
                        );
                    });
                });
                ui.add_space(8.0);
                ScrollArea::vertical()
                    .id_salt("server_list_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if servers.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("暂无服务器")
                                    .size(11.5)
                                    .color(TokyoNight::COMMENT),
                            );
                            return;
                        }
                        for (index, server) in servers {
                            let selected = self.backend.selected_server == Some(index);
                            let row_width = ui.available_width().max(1.0);
                            let (row_rect, _) =
                                ui.allocate_exact_size(Vec2::new(row_width, 48.0), Sense::hover());
                            let content_rect = row_rect.shrink2(Vec2::new(10.0, 5.0));
                            let actions_width = 78.0;
                            let info_rect = Rect::from_min_max(
                                content_rect.min,
                                egui::pos2(content_rect.max.x - actions_width, content_rect.max.y),
                            );
                            let actions_rect = Rect::from_min_max(
                                egui::pos2(content_rect.max.x - actions_width, content_rect.min.y),
                                content_rect.max,
                            );
                            let row_response = ui.interact(
                                row_rect,
                                ui.id().with(("server_row", index)),
                                Sense::click(),
                            );
                            let pointer_on_actions = ui.rect_contains_pointer(actions_rect);
                            let row_hovered = row_response.hovered() || pointer_on_actions;
                            ui.painter().rect_filled(
                                row_rect,
                                4.0,
                                if selected {
                                    Color32::from_rgb(20, 27, 40)
                                } else if row_hovered {
                                    Color32::from_rgb(18, 24, 36)
                                } else {
                                    Color32::TRANSPARENT
                                },
                            );
                            if selected {
                                let accent_rect = Rect::from_min_size(
                                    row_rect.min,
                                    Vec2::new(2.0, row_rect.height()),
                                );
                                ui.painter().rect_filled(accent_rect, 1.0, TokyoNight::BLUE);
                            }

                            ui.allocate_new_ui(UiBuilder::new().max_rect(info_rect), |ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&server.name)
                                            .size(12.0)
                                            .color(TokyoNight::FG_STRONG)
                                            .strong(),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{}@{}",
                                            server.username, server.host
                                        ))
                                        .size(10.5)
                                        .color(TokyoNight::COMMENT),
                                    );
                                });
                            });
                            ui.allocate_new_ui(UiBuilder::new().max_rect(actions_rect), |ui| {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if server_action_button(ui, ">", "连接").clicked() {
                                        self.backend.connect_server_session(index);
                                    }
                                    if server_action_button(ui, "x", "删除").clicked() {
                                        self.backend.request_delete_server(index);
                                    }
                                    if server_action_button(ui, "e", "编辑").clicked() {
                                        self.backend.open_edit_server_form(index);
                                    }
                                });
                            });
                            if row_response.clicked() && !pointer_on_actions {
                                let connected = self
                                    .terminal_for_server(index)
                                    .is_some_and(|terminal| terminal.connected);
                                self.backend.select_server_page(index, connected);
                            }
                            ui.add_space(3.0);
                        }
                    });
            });
    }
    fn render_sidebar_actions(&mut self, ui: &mut Ui) {
        soft_separator(ui);
        ui.label(
            RichText::new("操作")
                .size(11.0)
                .color(TokyoNight::COMMENT)
                .strong(),
        );
        ui.add_space(4.0);
        let tunnel_active = self.backend.current_tunnel_active();
        let tunnel_state = if tunnel_active {
            "已启用"
        } else {
            "未启用"
        };
        let tunnel = sidebar_action_row(ui, "隧道", tunnel_state, tunnel_active);
        if tunnel.clicked() {
            self.backend.open_tunnel_dialog();
        }
        let ai_state = if self.backend.ai_configured {
            "已启用"
        } else {
            "未启用"
        };
        let ai_settings = sidebar_action_row(ui, "AI 设置", ai_state, self.backend.ai_configured);
        if ai_settings.clicked() {
            self.backend.open_ai_settings();
        }
        let width = ui.available_width().max(1.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
        ui.painter().text(
            egui::pos2(rect.min.x, rect.center().y),
            Align2::LEFT_CENTER,
            self.backend.visible_ai_model(),
            egui::FontId::proportional(10.5),
            TokyoNight::COMMENT,
        );
    }
    fn render_sidebar_server_status(&mut self, ui: &mut Ui) {
        let selected_index = self.backend.selected_server;
        let current_connected = selected_index
            .and_then(|index| self.terminal_for_server(index))
            .is_some_and(|terminal| terminal.connected);
        let mut refresh_clicked = false;
        let card_response = Frame::NONE
            .fill(Color32::from_rgb(17, 22, 33))
            .stroke(Stroke::new(1.0, Color32::from_rgb(35, 43, 55)))
            .corner_radius(4.0)
            .inner_margin(Margin::symmetric(10, 9))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("当前服务器")
                            .size(12.0)
                            .color(TokyoNight::FG_STRONG)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if refresh_glyph_button(ui, "刷新").clicked() {
                            refresh_clicked = true;
                            if let Some(index) = selected_index {
                                let connected = self
                                    .terminal_for_server(index)
                                    .is_some_and(|terminal| terminal.connected);
                                if connected {
                                    self.backend.refresh_server_metrics(index);
                                    self.backend.refresh_files_current_path();
                                    self.backend.status_message = "状态已更新".to_string();
                                } else {
                                    self.backend.status_message = "未连接".to_string();
                                }
                            }
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if current_connected {
                        "连接中"
                    } else {
                        "未连接"
                    })
                    .size(11.0)
                    .color(if current_connected {
                        TokyoNight::GREEN
                    } else {
                        TokyoNight::COMMENT
                    }),
                );
                ui.add_space(6.0);
                if let Some(index) = selected_index {
                    if let Some(server) = self.backend.servers.get(index) {
                        ui.label(
                            RichText::new(&server.name)
                                .size(12.0)
                                .color(TokyoNight::FG_STRONG)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{}@{}:{}",
                                server.username, server.host, server.port
                            ))
                            .size(10.8)
                            .color(TokyoNight::COMMENT),
                        );
                        if current_connected {
                            if let Some(metrics) = self
                                .backend
                                .workspaces
                                .get(index)
                                .and_then(|workspace| workspace.metrics.as_ref())
                            {
                                ui.add_space(6.0);
                                metric_bar(ui, "CPU", metrics.cpu_percent);
                                metric_bar(ui, "内存", metrics.memory_percent);
                                metric_bar(ui, "磁盘", metrics.disk_percent);
                                if let Some(rx) = metrics.rx_bytes_per_sec {
                                    compact_pair(ui, "下行", &format_rate(rx));
                                }
                                if let Some(tx) = metrics.tx_bytes_per_sec {
                                    compact_pair(ui, "上行", &format_rate(tx));
                                }
                                if let Some(load) = metrics.load_average.as_deref() {
                                    ui.add_space(2.0);
                                    compact_pair(ui, "负载", load);
                                }
                            }
                        }
                    }
                }
            })
            .response;
        if card_response.clicked() && !refresh_clicked {
            if let Some(index) = selected_index {
                let connected = self
                    .terminal_for_server(index)
                    .is_some_and(|terminal| terminal.connected);
                self.backend.select_server_page(index, connected);
            }
        }
    }
    fn render_workspace(&mut self, ui: &mut Ui, ctx: &Context) {
        self.backend.poll_file_manager();
        Frame::NONE.fill(TokyoNight::BG).show(ui, |ui| {
            let rect = ui.max_rect();
            let tab_height = 34.0;
            let splitter_height = 6.0;
            let available_after_tabs = (rect.height() - tab_height).max(1.0);
            let min_file_height = 120.0;
            let max_file_height = (available_after_tabs - 180.0).max(min_file_height);
            self.file_panel_height = self
                .file_panel_height
                .clamp(min_file_height, max_file_height);
            let file_height = self.file_panel_height;
            let terminal_height = (available_after_tabs - file_height - splitter_height).max(1.0);
            let tab_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), tab_height));
            let terminal_rect = Rect::from_min_size(
                egui::pos2(rect.min.x, rect.min.y + tab_height),
                Vec2::new(rect.width(), terminal_height),
            );
            let splitter_rect = Rect::from_min_size(
                egui::pos2(rect.min.x, rect.min.y + tab_height + terminal_height),
                Vec2::new(rect.width(), splitter_height),
            );
            let file_rect = Rect::from_min_max(
                egui::pos2(
                    rect.min.x,
                    rect.min.y + tab_height + terminal_height + splitter_height,
                ),
                rect.max,
            );

            ui.allocate_new_ui(UiBuilder::new().max_rect(tab_rect), |ui| {
                self.render_session_tabs(ui);
            });
            ui.allocate_new_ui(UiBuilder::new().max_rect(terminal_rect), |ui| {
                Frame::NONE
                    .fill(TokyoNight::BG_DARK)
                    .stroke(Stroke::new(1.0, Color32::from_rgb(39, 47, 59)))
                    .corner_radius(0.0)
                    .inner_margin(Margin::same(0))
                    .show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        let ai_panel_height = self.ai_command_panel_height();
                        let selected = self.backend.selected_server;
                        let mut submitted = None;
                        if let Some(index) = selected {
                            if let Some(terminal) = self.terminal_for_server_mut(index) {
                                let result = terminal.render_terminal_with_bottom_space(
                                    ui,
                                    ctx,
                                    ai_panel_height,
                                );
                                submitted = result.submitted_line;
                                let explain_text = result.selected_text.clone();
                                let explain_pos = result.selection_tip_pos;
                                if result.response.secondary_clicked() {
                                    self.terminal_context_menu = Some(TerminalContextMenuState {
                                        pos: ctx
                                            .pointer_latest_pos()
                                            .unwrap_or(result.response.rect.left_top()),
                                        selected_text: explain_text,
                                        explanation_anchor: explain_pos,
                                    });
                                }
                            }
                        }
                        if let Some(input) = submitted {
                            self.handle_terminal_submission(input);
                            ctx.request_repaint();
                        }
                        if ai_panel_height > 0.0 {
                            self.render_ai_command_panel(ui, ctx);
                        }
                        self.render_ai_explanation_tip(ui, ctx);
                    });
            });
            ui.allocate_new_ui(UiBuilder::new().max_rect(splitter_rect), |ui| {
                let (drag_rect, response) =
                    ui.allocate_exact_size(splitter_rect.size(), Sense::click_and_drag());
                if response.double_clicked() {
                    self.file_panel_height =
                        DEFAULT_FILE_PANEL_HEIGHT.clamp(min_file_height, max_file_height);
                    ui.ctx().request_repaint();
                }
                if response.dragged() {
                    let delta_y = ui.input(|input| input.pointer.delta().y);
                    self.file_panel_height =
                        (self.file_panel_height - delta_y).clamp(min_file_height, max_file_height);
                    ui.ctx().request_repaint();
                }
                let fill = if response.hovered() || response.dragged() {
                    Color32::from_rgb(46, 56, 72)
                } else {
                    Color32::from_rgb(30, 37, 48)
                };
                ui.painter().rect_filled(drag_rect, 0.0, fill);
                let center_y = drag_rect.center().y;
                ui.painter().line_segment(
                    [
                        egui::pos2(drag_rect.center().x - 18.0, center_y),
                        egui::pos2(drag_rect.center().x + 18.0, center_y),
                    ],
                    Stroke::new(1.0, Color32::from_rgb(92, 103, 118)),
                );
            });
            ui.allocate_new_ui(UiBuilder::new().max_rect(file_rect), |ui| {
                self.render_file_dock_v3(ui);
            });
        });
    }

    fn render_session_tabs(&mut self, ui: &mut Ui) {
        Frame::NONE
            .fill(Color32::from_rgb(18, 23, 31))
            .stroke(Stroke::new(1.0, Color32::from_rgb(38, 45, 57)))
            .inner_margin(Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ScrollArea::horizontal()
                    .id_salt("terminal_session_tabs")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let Some(server_index) = self.backend.selected_server else {
                                ui.add_space(2.0);
                                return;
                            };
                            let Some(workspace) = self.backend.workspaces.get(server_index) else {
                                ui.add_space(2.0);
                                return;
                            };
                            let selected_index = workspace.selected_session;
                            let session_count = workspace.sessions.len();
                            let sessions = workspace
                                .sessions
                                .iter()
                                .enumerate()
                                .map(|(index, terminal)| {
                                    let label = if terminal.connected {
                                        format!("{}@{}", terminal.username, terminal.host)
                                    } else if session_count > 1 {
                                        format!("\u{672a}\u{8fde}\u{63a5} {}", index + 1)
                                    } else {
                                        "\u{672a}\u{8fde}\u{63a5}".to_string()
                                    };
                                    (index, terminal.connected, label)
                                })
                                .collect::<Vec<_>>();

                            for (index, connected, label) in sessions {
                                let response =
                                    tab_chip(ui, index, &label, index == selected_index, connected);
                                if response.close_clicked {
                                    self.close_terminal_session(server_index, index);
                                    break;
                                }
                                if response.tab_response.clicked() {
                                    self.backend.select_terminal_session(server_index, index);
                                }
                                ui.add_space(4.0);
                            }
                            if session_add_button(ui).clicked() {
                                self.new_terminal_session();
                            }
                        });
                    });
            });
    }

    fn ai_command_panel_height(&self) -> f32 {
        if self.backend.show_command_dialog {
            154.0
        } else if self.backend.ai_busy && !self.backend.pending_ai_request.trim().is_empty() {
            44.0
        } else {
            0.0
        }
    }

    fn render_ai_command_panel(&mut self, ui: &mut Ui, ctx: &Context) {
        if self.backend.show_command_dialog {
            self.render_ai_command_overlay(ui);
        } else {
            self.render_ai_generating_overlay(ui, ctx);
        }
    }

    fn render_ai_generating_overlay(&self, ui: &mut Ui, ctx: &Context) {
        if !self.backend.ai_busy
            || self.backend.pending_ai_request.trim().is_empty()
            || self.backend.show_command_dialog
        {
            return;
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(120));
        let bounds = ui.max_rect();
        let width = 210.0_f32.min((bounds.width() - 24.0).max(120.0));
        let height = 34.0;
        let rect = ai_terminal_panel_rect(bounds, width, height);
        ui.painter()
            .rect_filled(rect, 4.0, Color32::from_rgb(17, 22, 30));
        ui.painter().rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, Color32::from_rgb(48, 58, 74)),
            egui::StrokeKind::Inside,
        );

        let center = egui::pos2(rect.min.x + 18.0, rect.center().y);
        let t = ctx.input(|input| input.time) as f32;
        for index in 0..8 {
            let angle = t * 5.2 + index as f32 * std::f32::consts::TAU / 8.0;
            let alpha = 0.25 + index as f32 * 0.08;
            let pos = center + Vec2::angled(angle) * 7.0;
            ui.painter()
                .circle_filled(pos, 1.6, TokyoNight::BLUE.gamma_multiply(alpha.min(1.0)));
        }
        ui.painter().text(
            egui::pos2(rect.min.x + 36.0, rect.center().y),
            Align2::LEFT_CENTER,
            "AI 正在生成命令",
            FontId::new(12.0, FontFamily::Proportional),
            TokyoNight::FG,
        );
    }

    fn render_ai_command_overlay(&mut self, ui: &mut Ui) {
        if !self.backend.show_command_dialog {
            return;
        }
        let Some(suggestion) = self.backend.pending_suggestion.clone() else {
            self.backend.dismiss_pending_command();
            return;
        };

        let bounds = ui.max_rect();
        let width = 460.0_f32.min((bounds.width() - 24.0).max(320.0));
        let height = 144.0_f32.min((bounds.height() - 8.0).max(132.0));
        let rect = ai_terminal_panel_rect(bounds, width, height);
        ui.allocate_rect(rect, Sense::hover());
        ui.painter()
            .rect_filled(rect, 4.0, Color32::from_rgb(15, 20, 28));
        ui.painter().rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, Color32::from_rgb(42, 51, 66)),
            egui::StrokeKind::Inside,
        );

        let content_rect = Rect::from_min_max(
            egui::pos2(rect.min.x + 12.0, rect.min.y + 7.0),
            egui::pos2(rect.max.x - 12.0, rect.max.y - 72.0),
        );
        ui.allocate_new_ui(UiBuilder::new().max_rect(content_rect), |ui| {
            ui.set_width(content_rect.width());
            ui.set_clip_rect(content_rect);
            let risk_color = if suggestion.risk_level == "high" {
                TokyoNight::RED
            } else if suggestion.risk_level == "medium" {
                TokyoNight::YELLOW
            } else {
                TokyoNight::GREEN
            };
            ui.horizontal(|ui| {
                let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 14.0), Sense::hover());
                ui.painter()
                    .circle_filled(dot_rect.center(), 3.2, risk_color);
                ui.label(
                    RichText::new(risk_label(&suggestion.risk_level))
                        .size(12.0)
                        .color(risk_color)
                        .strong(),
                );
                ui.label(
                    RichText::new(compact_inline_text(
                        &strip_risk_prefix(&suggestion.risk_note),
                        46,
                    ))
                    .size(12.0)
                    .color(TokyoNight::FG),
                );
            });
            ui.add_space(1.0);
            ui.label(
                RichText::new(format!(
                    "解释：{}",
                    compact_inline_text(&suggestion.explanation, 54)
                ))
                .size(12.0)
                .color(TokyoNight::FG),
            );
        });

        let input_rect = Rect::from_min_max(
            egui::pos2(rect.min.x + 12.0, rect.max.y - 66.0),
            egui::pos2(rect.max.x - 12.0, rect.max.y - 38.0),
        );
        ui.allocate_new_ui(UiBuilder::new().max_rect(input_rect), |ui| {
            ui.set_clip_rect(input_rect);
            dark_text_input(
                ui,
                &mut self.backend.editable_command,
                input_rect.width(),
                false,
            );
        });

        let button_rect = Rect::from_min_max(
            egui::pos2(rect.min.x + 12.0, rect.max.y - 36.0),
            egui::pos2(rect.max.x - 12.0, rect.max.y - 8.0),
        );
        ui.allocate_new_ui(UiBuilder::new().max_rect(button_rect), |ui| {
            ui.set_clip_rect(button_rect);
            let button_size = Vec2::new(64.0, 28.0);
            let button_gap = 18.0;
            let execute_rect = Rect::from_min_size(
                egui::pos2(button_rect.max.x - button_size.x, button_rect.min.y),
                button_size,
            );
            let cancel_rect = Rect::from_min_size(
                egui::pos2(
                    execute_rect.min.x - button_gap - button_size.x,
                    button_rect.min.y,
                ),
                button_size,
            );
            if ui
                .put(
                    cancel_rect,
                    Button::new(RichText::new("取消").size(12.0).color(TokyoNight::COMMENT))
                        .fill(TokyoNight::SURFACE2)
                        .stroke(Stroke::new(1.0, TokyoNight::LINE)),
                )
                .clicked()
            {
                self.backend.cancel_pending_command();
            }
            if ui
                .put(
                    execute_rect,
                    Button::new(
                        RichText::new("执行")
                            .size(12.0)
                            .color(TokyoNight::FG_STRONG),
                    )
                    .fill(Color32::from_rgb(35, 70, 120))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(72, 112, 170))),
                )
                .clicked()
            {
                let command = self.backend.editable_command.trim().to_string();
                if command.is_empty() {
                    self.backend.status_message = "命令为空".to_string();
                } else if let Some(terminal) = self.current_terminal() {
                    if terminal.connected {
                        terminal.send_command(&command);
                        self.backend.status_message = "命令已发送".to_string();
                        self.backend.dismiss_pending_command();
                    } else {
                        self.backend.status_message = "未连接".to_string();
                    }
                }
            }
        });
    }

    fn render_ai_explanation_tip(&mut self, ui: &mut Ui, ctx: &Context) {
        if self.ai_explanation_dismissed {
            return;
        }
        let loading = self.backend.ai_busy
            && self.backend.ai_explanation.is_none()
            && self.ai_explanation_anchor.is_some();
        let result = self
            .backend
            .ai_explanation
            .as_ref()
            .map(|explanation| explanation.analysis.clone());
        if !loading && result.as_deref().unwrap_or_default().trim().is_empty() {
            return;
        }

        let bounds = ui.max_rect();
        let margin = 10.0;
        let anchor = self
            .ai_explanation_anchor
            .unwrap_or_else(|| egui::pos2(bounds.min.x + 24.0, bounds.min.y + 42.0));
        let width = 280.0_f32.min((bounds.width() - margin * 2.0).max(160.0));
        let max_height = (bounds.height() * 0.55).clamp(54.0, 210.0);
        let height = if loading {
            30.0_f32
        } else {
            ai_explanation_tip_height(result.as_deref().unwrap_or_default(), width)
        }
        .min(max_height)
        .min((bounds.height() - margin * 2.0).max(44.0));
        let mut min = egui::pos2(anchor.x + 8.0, anchor.y + 6.0);
        if min.x + width > bounds.max.x - margin {
            min.x = (bounds.max.x - width - margin).max(bounds.min.x + margin);
        }
        if min.y + height > bounds.max.y - margin {
            min.y = (anchor.y - height - 8.0).max(bounds.min.y + 10.0);
        }
        if min.y + height > bounds.max.y - margin {
            min.y = (bounds.max.y - height - margin).max(bounds.min.y + margin);
        }
        let rect = Rect::from_min_size(min, Vec2::new(width, height));
        ui.allocate_rect(rect, Sense::hover());
        ui.painter()
            .rect_filled(rect, 4.0, Color32::from_rgb(15, 20, 28));

        let close_rect = Rect::from_min_size(
            egui::pos2(rect.max.x - 22.0, rect.min.y + 4.0),
            Vec2::new(16.0, 16.0),
        );
        let close_response = ui.allocate_rect(close_rect, Sense::click());
        let close_color = if close_response.hovered() {
            TokyoNight::FG_STRONG
        } else {
            TokyoNight::COMMENT
        };
        ui.painter().text(
            close_rect.center(),
            Align2::CENTER_CENTER,
            "x",
            FontId::new(11.0, FontFamily::Proportional),
            close_color,
        );
        if close_response.clicked() {
            self.ai_explanation_dismissed = true;
            self.backend.clear_ai_explanation_for_current_server();
            return;
        }

        if loading {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
            let center = egui::pos2(rect.min.x + 15.0, rect.center().y);
            let t = ctx.input(|input| input.time) as f32;
            for index in 0..8 {
                let angle = t * 5.2 + index as f32 * std::f32::consts::TAU / 8.0;
                let alpha = 0.25 + index as f32 * 0.08;
                ui.painter().circle_filled(
                    center + Vec2::angled(angle) * 5.5,
                    1.25,
                    TokyoNight::BLUE.gamma_multiply(alpha.min(1.0)),
                );
            }
            ui.painter().text(
                egui::pos2(rect.min.x + 30.0, rect.center().y),
                Align2::LEFT_CENTER,
                "AI 正在解释",
                FontId::new(11.0, FontFamily::Proportional),
                TokyoNight::FG,
            );
            return;
        }

        let text = result.unwrap_or_default();
        let content_rect = Rect::from_min_max(
            egui::pos2(rect.min.x + 8.0, rect.min.y + 6.0),
            egui::pos2(rect.max.x - 26.0, rect.max.y - 6.0),
        );
        ui.allocate_new_ui(UiBuilder::new().max_rect(content_rect), |ui| {
            ui.set_width(content_rect.width().max(1.0));
            ui.set_clip_rect(content_rect);
            ui.label(
                RichText::new("AI 解释")
                    .size(10.0)
                    .color(TokyoNight::COMMENT),
            );
            ui.add_space(2.0);
            ScrollArea::vertical()
                .id_salt("ai_explanation_tip_scroll")
                .max_height((content_rect.height() - 15.0).max(18.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(content_rect.width().max(1.0));
                    ui.label(RichText::new(text).size(11.0).color(TokyoNight::FG));
                });
        });
    }

    fn render_file_dock_v3(&mut self, ui: &mut Ui) {
        Frame::NONE
            .fill(FileManagerLight::BG)
            .stroke(Stroke::new(1.0, FileManagerLight::BORDER))
            .corner_radius(0.0)
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let width = ui.available_width();
                let height = ui.available_height().max(1.0);
                let tree_w = 276.0_f32.min((width * 0.28).max(220.0));
                let split_w = 4.0;
                let table_w = (width - tree_w - split_w).max(1.0);
                let tree_rect = Rect::from_min_size(rect.min, Vec2::new(tree_w, height));
                let split_rect = Rect::from_min_size(
                    egui::pos2(rect.min.x + tree_w, rect.min.y),
                    Vec2::new(split_w, height),
                );
                let table_rect = Rect::from_min_size(
                    egui::pos2(rect.min.x + tree_w + split_w, rect.min.y),
                    Vec2::new(table_w, height),
                );

                ui.allocate_new_ui(UiBuilder::new().max_rect(tree_rect), |ui| {
                    self.render_remote_tree_v3(ui);
                });
                ui.allocate_new_ui(UiBuilder::new().max_rect(split_rect), |ui| {
                    ui.painter()
                        .rect_filled(ui.max_rect(), 0.0, FileManagerLight::SPLITTER);
                });
                ui.allocate_new_ui(UiBuilder::new().max_rect(table_rect), |ui| {
                    self.render_remote_table_v3(ui);
                });
            });
    }

    fn render_remote_tree_v3(&mut self, ui: &mut Ui) {
        Frame::NONE
            .fill(FileManagerLight::TREE_BG)
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.set_min_height(ui.available_height());
                let Some(file_state) = self.file_state() else {
                    return;
                };
                let path = if file_state.current_path.is_empty() {
                    "/".to_string()
                } else {
                    file_state.current_path.clone()
                };
                let source_entries = if file_state.root_entries.is_empty() && path == "/" {
                    file_state.entries.clone()
                } else {
                    file_state.root_entries.clone()
                };
                ScrollArea::vertical()
                    .id_salt("remote_tree_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if file_tree_row_v3(ui, "v", "/", path == "/", 0).clicked() {
                            self.backend.open_remote_directory("/".to_string());
                        }
                        let directories: Vec<_> = source_entries
                            .iter()
                            .filter(|entry| entry.is_dir)
                            .cloned()
                            .collect();
                        for entry in directories {
                            let selected = path == entry.path
                                || path
                                    .starts_with(&format!("{}/", entry.path.trim_end_matches('/')));
                            let expander = if selected { "v" } else { ">" };
                            if file_tree_row_v3(ui, expander, &entry.name, selected, 1).clicked() {
                                self.backend.open_remote_directory(entry.path);
                            }
                        }
                    });
            });
    }

    fn render_file_toolbar_v3(&mut self, ui: &mut Ui) {
        Frame::NONE
            .fill(FileManagerLight::TOOLBAR)
            .stroke(Stroke::new(1.0, Color32::from_rgb(31, 38, 49)))
            .inner_margin(Margin::symmetric(8, 2))
            .show(ui, |ui| {
                let path = self
                    .file_state()
                    .map(|state| {
                        if state.current_path.is_empty() {
                            "/".to_string()
                        } else {
                            state.current_path.clone()
                        }
                    })
                    .unwrap_or_else(|| "/".to_string());
                ui.horizontal(|ui| {
                    ui.add_space(3.0);
                    let actions_width = 150.0;
                    let path_width = (ui.available_width() - actions_width).max(80.0);
                    ui.add_sized(
                        [path_width, 22.0],
                        egui::Label::new(
                            RichText::new(ellipsize_middle(&path, 72))
                                .size(13.0)
                                .color(FileManagerLight::TEXT)
                                .monospace(),
                        )
                        .truncate(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(4.0);
                        if file_toolbar_icon_button(ui, FileToolIcon::Parent, "返回上级目录")
                            .clicked()
                        {
                            self.backend.open_parent_directory();
                        }
                        if file_toolbar_icon_button(ui, FileToolIcon::Refresh, "刷新").clicked() {
                            self.backend.refresh_files_current_path();
                        }
                        if file_toolbar_icon_button(ui, FileToolIcon::Delete, "删除").clicked() {
                            self.backend.delete_selected_remote_entry();
                        }
                        if file_toolbar_icon_button(ui, FileToolIcon::Download, "下载").clicked()
                        {
                            match self
                                .file_state()
                                .and_then(|state| state.selected_entry.as_ref())
                            {
                                Some(entry) if !entry.is_dir => {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .set_file_name(&entry.name)
                                        .save_file()
                                    {
                                        self.backend.download_selected_remote_file(path);
                                    }
                                }
                                Some(_) => {
                                    self.backend.status_message =
                                        "暂不支持下载目录，请选择文件。".to_string();
                                }
                                None => {
                                    self.backend.status_message =
                                        "请先选择要下载的远程文件。".to_string();
                                }
                            }
                        }
                        if file_toolbar_icon_button(ui, FileToolIcon::Upload, "上传").clicked() {
                            if let Some(path) = rfd::FileDialog::new().pick_file() {
                                self.backend.upload_local_file(path);
                            }
                        }
                        if file_toolbar_icon_button(ui, FileToolIcon::NewFolder, "新建文件夹")
                            .clicked()
                        {
                            if let Some(state) = self.file_state_mut() {
                                state.creating_dir = true;
                                state.new_dir_name.clear();
                                state.renaming_entry = None;
                                state.rename_name.clear();
                            }
                        }
                    });
                });
            });
    }

    fn render_remote_table_v3(&mut self, ui: &mut Ui) {
        Frame::NONE
            .fill(FileManagerLight::BG)
            .inner_margin(Margin::same(0))
            .show(ui, |ui| {
                ui.set_min_height(ui.available_height());
                self.render_file_toolbar_v3(ui);

                let table_width = ui.available_width().max(1.0);
                self.file_table_columns.fit_to_width(table_width);
                let [name_w, size_w, type_w, owner_w, perm_w, modified_w] =
                    self.file_table_columns.widths;

                Grid::new("remote_file_header_v3")
                    .num_columns(6)
                    .spacing([0.0, 0.0])
                    .striped(false)
                    .show(ui, |ui| {
                        resizable_file_table_header(ui, "名称", 0, &mut self.file_table_columns);
                        resizable_file_table_header(ui, "大小", 1, &mut self.file_table_columns);
                        resizable_file_table_header(ui, "类型", 2, &mut self.file_table_columns);
                        resizable_file_table_header(ui, "用户/组", 3, &mut self.file_table_columns);
                        resizable_file_table_header(ui, "权限", 4, &mut self.file_table_columns);
                        resizable_file_table_header(
                            ui,
                            "修改时间",
                            5,
                            &mut self.file_table_columns,
                        );
                        ui.end_row();
                    });

                ScrollArea::vertical()
                    .id_salt("remote_table_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_width(self.file_table_columns.widths.iter().sum::<f32>());
                        Grid::new("remote_file_table_v3")
                            .num_columns(6)
                            .spacing([0.0, 0.0])
                            .striped(false)
                            .show(ui, |ui| {
                                let current_path = self
                                    .file_state()
                                    .map(|state| state.current_path.clone())
                                    .unwrap_or_default();
                                if !current_path.is_empty() && current_path != "/" {
                                    let response = file_parent_row_cell_v3(ui, name_w);
                                    file_table_cell_light(ui, "", size_w, 0, false, false);
                                    file_table_cell_light(ui, "目录", type_w, 0, false, false);
                                    file_table_cell_light(ui, "", owner_w, 0, false, false);
                                    file_table_cell_light(ui, "", perm_w, 0, false, false);
                                    file_table_cell_light(ui, "", modified_w, 0, false, false);
                                    ui.end_row();
                                    if response.clicked() || response.double_clicked() {
                                        self.backend.open_parent_directory();
                                    }
                                }
                                let entries = self
                                    .file_state()
                                    .map(|state| state.entries.clone())
                                    .unwrap_or_default();
                                let new_row_index = entries.len();

                                for (row_index, entry) in entries.into_iter().enumerate() {
                                    let menu_entry = entry.clone();
                                    let renaming = self
                                        .file_state()
                                        .and_then(|state| state.renaming_entry.as_ref())
                                        .is_some_and(|renaming| renaming.path == entry.path);
                                    let selected = self
                                        .file_state()
                                        .and_then(|state| state.selected_entry.as_ref())
                                        .is_some_and(|selected| selected.path == entry.path);
                                    let response = if renaming {
                                        if let Some(state) = self.file_state_mut() {
                                            file_rename_row_cell_v3(
                                                ui,
                                                &mut state.rename_name,
                                                name_w,
                                                row_index,
                                                entry.is_dir,
                                            )
                                        } else {
                                            return;
                                        }
                                    } else {
                                        file_table_name_cell_v3(
                                            ui,
                                            &entry.name,
                                            name_w,
                                            row_index,
                                            entry.is_dir,
                                            selected,
                                        )
                                    };
                                    file_table_cell_light(
                                        ui,
                                        &entry.size,
                                        size_w,
                                        row_index,
                                        false,
                                        selected,
                                    );
                                    file_table_cell_light(
                                        ui,
                                        &entry.kind,
                                        type_w,
                                        row_index,
                                        false,
                                        selected,
                                    );
                                    file_table_cell_light(
                                        ui,
                                        &entry.owner_group,
                                        owner_w,
                                        row_index,
                                        false,
                                        selected,
                                    );
                                    file_table_cell_light(
                                        ui,
                                        &entry.permissions,
                                        perm_w,
                                        row_index,
                                        false,
                                        selected,
                                    );
                                    let rename_confirm = if renaming {
                                        file_new_dir_actions_cell_v3(ui, modified_w).clicked()
                                    } else {
                                        file_table_cell_light(
                                            ui,
                                            &entry.modified,
                                            modified_w,
                                            row_index,
                                            false,
                                            selected,
                                        );
                                        false
                                    };
                                    ui.end_row();

                                    if renaming {
                                        if rename_confirm
                                            || (response.lost_focus()
                                                && ui.input(|input| {
                                                    input.key_pressed(egui::Key::Enter)
                                                }))
                                        {
                                            self.backend.submit_remote_rename();
                                        }
                                        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                                            if let Some(state) = self.file_state_mut() {
                                                state.renaming_entry = None;
                                                state.rename_name.clear();
                                            }
                                        }
                                    } else if response.double_clicked() {
                                        if entry.is_dir {
                                            self.backend.open_remote_directory(entry.path.clone());
                                        } else {
                                            self.backend.open_remote_file_editor(entry.clone());
                                        }
                                    } else if response.clicked() {
                                        self.backend.select_remote_entry(entry.clone());
                                    }
                                    if response.secondary_clicked() {
                                        self.file_context_menu = Some(FileContextMenuState {
                                            pos: ui
                                                .ctx()
                                                .pointer_latest_pos()
                                                .unwrap_or(response.rect.left_top()),
                                            entry: menu_entry.clone(),
                                        });
                                    }
                                }
                                let mut create_dir_requested = false;
                                let mut cancel_dir_requested = false;
                                if self.file_state().is_some_and(|state| state.creating_dir) {
                                    let response = if let Some(state) = self.file_state_mut() {
                                        file_new_dir_row_cell_v3(
                                            ui,
                                            &mut state.new_dir_name,
                                            name_w,
                                        )
                                    } else {
                                        return;
                                    };
                                    file_table_cell_light(
                                        ui,
                                        "",
                                        size_w,
                                        new_row_index,
                                        false,
                                        false,
                                    );
                                    file_table_cell_light(
                                        ui,
                                        "目录",
                                        type_w,
                                        new_row_index,
                                        false,
                                        false,
                                    );
                                    file_table_cell_light(
                                        ui,
                                        "",
                                        owner_w,
                                        new_row_index,
                                        false,
                                        false,
                                    );
                                    file_table_cell_light(
                                        ui,
                                        "",
                                        perm_w,
                                        new_row_index,
                                        false,
                                        false,
                                    );
                                    let actions_response =
                                        file_new_dir_actions_cell_v3(ui, modified_w);
                                    ui.end_row();
                                    if response.lost_focus()
                                        && ui.input(|input| input.key_pressed(egui::Key::Enter))
                                    {
                                        create_dir_requested = true;
                                    }
                                    if response.lost_focus()
                                        && self.file_state().is_some_and(|state| {
                                            state.new_dir_name.trim().is_empty()
                                        })
                                    {
                                        cancel_dir_requested = true;
                                    }
                                    if actions_response.clicked() {
                                        create_dir_requested = true;
                                    }
                                    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                                        cancel_dir_requested = true;
                                    }
                                }
                                if create_dir_requested {
                                    self.backend.create_remote_directory();
                                }
                                if cancel_dir_requested {
                                    if let Some(state) = self.file_state_mut() {
                                        state.creating_dir = false;
                                        state.new_dir_name.clear();
                                    }
                                }
                            });
                    });
            });
    }

    fn render_status_bar(&mut self, ctx: &Context) {
        let terminal_status = self
            .current_terminal()
            .map(|terminal| terminal.status.clone())
            .unwrap_or_else(|| "未连接".to_string());
        let terminal_cols = self
            .current_terminal()
            .map(|terminal| terminal.term_cols())
            .unwrap_or(80);
        let terminal_rows = self
            .current_terminal()
            .map(|terminal| terminal.term_rows())
            .unwrap_or(24);
        TopBottomPanel::bottom("native_status_bar")
            .exact_height(24.0)
            .frame(
                Frame::NONE
                    .fill(TokyoNight::SURFACE0)
                    .stroke(Stroke::new(1.0, TokyoNight::LINE)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(8.0);
                    ui.label(RichText::new("o").size(8.0).color(self.connection_color()));
                    ui.label(
                        RichText::new(&terminal_status)
                            .size(11.0)
                            .color(TokyoNight::COMMENT),
                    );
                    if self.backend.status_message != terminal_status {
                        ui.separator();
                        ui.label(
                            RichText::new(&self.backend.status_message)
                                .size(11.0)
                                .color(TokyoNight::COMMENT),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} x {}", terminal_cols, terminal_rows))
                                .size(11.0)
                                .color(TokyoNight::COMMENT),
                        );
                        ui.label(
                            RichText::new(self.backend.visible_ai_model())
                                .size(11.0)
                                .color(TokyoNight::BLUE),
                        );
                        ui.separator();
                        ui.label(
                            RichText::new(if self.backend.ai_configured {
                                "AI 已启用"
                            } else {
                                "AI 未启用"
                            })
                            .size(11.0)
                            .color(if self.backend.ai_configured {
                                TokyoNight::GREEN
                            } else {
                                TokyoNight::YELLOW
                            }),
                        );
                    });
                });
            });
    }

    fn render_ai_settings_window(&mut self, ctx: &Context) {
        if !self.backend.show_ai_settings {
            return;
        }
        self.backend.poll_model_list();
        let pos = popup_pos(ctx, &mut self.ai_settings_pos, Vec2::new(460.0, 330.0));

        egui::Window::new("ai_settings_dialog")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .fixed_pos(pos)
            .fixed_size(Vec2::new(460.0, 330.0))
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(17, 22, 30))
                    .stroke(Stroke::new(1.0, TokyoNight::LINE))
                    .corner_radius(4.0)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_width(424.0);
                drag_popup_title_bar(ui, &mut self.ai_settings_pos, 424.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("AI 设置")
                            .size(15.0)
                            .color(TokyoNight::FG_STRONG)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if window_button(ui, "x", "关闭").clicked() {
                            self.backend.show_ai_settings = false;
                        }
                    });
                });
                soft_separator(ui);
                form_label(ui, "OpenAI Base URL");
                let base_url_response =
                    dark_text_input(ui, &mut self.backend.ai_config.base_url, 424.0, false);
                if base_url_response.lost_focus() && base_url_response.changed() {
                    self.backend.auto_fetch_models_for_current_base_url();
                }
                form_label(ui, "模型");
                ui.horizontal(|ui| {
                    self.render_model_picker(ui);
                    let text = if self.backend.model_list_loading {
                        "获取中"
                    } else {
                        "获取模型"
                    };
                    if secondary_button(ui, text).clicked() {
                        self.backend.fetch_available_models();
                    }
                });
                form_label(ui, "API Key");
                dark_text_input(ui, &mut self.backend.ai_key_input, 424.0, true);
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, "保存").clicked() {
                        self.backend.save_ai_config();
                    }
                    if secondary_button(ui, "清空").clicked() {
                        self.backend.clear_ai_key();
                    }
                    if secondary_button(ui, "取消").clicked() {
                        self.backend.show_ai_settings = false;
                    }
                });
            });
    }

    fn render_model_picker(&mut self, ui: &mut Ui) {
        let popup_id = ui.make_persistent_id("model_picker_popup");
        let display_model = if self.backend.available_models.is_empty() {
            "请先获取模型"
        } else {
            &self.backend.ai_config.model
        };
        let response =
            dark_dropdown_button_colored(ui, display_model, 326.0, TokyoNight::FG_STRONG);
        if response.clicked() && !self.backend.available_models.is_empty() {
            ui.memory_mut(|memory| memory.toggle_popup(popup_id));
        }
        let popup_open = ui.memory(|memory| memory.is_popup_open(popup_id));
        if popup_open {
            let popup_pos = response.rect.left_bottom() + Vec2::new(0.0, 3.0);
            Area::new(popup_id)
                .order(Order::Foreground)
                .fixed_pos(popup_pos)
                .show(ui.ctx(), |ui| {
                    Frame::NONE
                        .fill(Color32::from_rgb(13, 17, 23))
                        .stroke(Stroke::new(1.0, TokyoNight::LINE))
                        .corner_radius(3.0)
                        .inner_margin(Margin::same(4))
                        .show(ui, |ui| {
                            ui.set_min_width(318.0);
                            ScrollArea::vertical()
                                .id_salt("model_picker_scroll")
                                .max_height(220.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    let models = self.backend.available_models.clone();
                                    for model in models {
                                        if dark_dropdown_item(
                                            ui,
                                            &model,
                                            self.backend.ai_config.model == model,
                                            310.0,
                                        )
                                        .clicked()
                                        {
                                            self.backend.set_model_from_list(model);
                                            ui.memory_mut(|memory| memory.close_popup());
                                        }
                                    }
                                });
                        });
                });
        }
    }

    fn render_server_sheet(&mut self, ctx: &Context) {
        if !self.backend.show_server_form {
            return;
        }
        let pos = popup_pos(ctx, &mut self.server_sheet_pos, Vec2::new(340.0, 300.0));
        egui::Window::new("server_side_sheet")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .fixed_pos(pos)
            .fixed_size(Vec2::new(340.0, 300.0))
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(17, 22, 30))
                    .stroke(Stroke::new(1.0, TokyoNight::LINE))
                    .corner_radius(4.0)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_width(304.0);
                drag_popup_title_bar(ui, &mut self.server_sheet_pos, 304.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if self.backend.editing_server.is_some() {
                            "编辑服务器"
                        } else {
                            "添加服务器"
                        })
                        .size(15.0)
                        .color(TokyoNight::FG_STRONG)
                        .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if window_button(ui, "x", "关闭").clicked() {
                            self.backend.cancel_server_form();
                        }
                    });
                });
                soft_separator(ui);
                form_label(ui, "名称");
                dark_text_input(ui, &mut self.backend.server_draft.name, 304.0, false);
                form_label(ui, "主机");
                dark_text_input(ui, &mut self.backend.server_draft.host, 304.0, false);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        form_label(ui, "端口");
                        dark_text_input(ui, &mut self.backend.server_draft.port, 78.0, false);
                    });
                    ui.vertical(|ui| {
                        form_label(ui, "用户名");
                        dark_text_input(ui, &mut self.backend.server_draft.username, 218.0, false);
                    });
                });
                form_label(ui, "密码");
                dark_text_input(ui, &mut self.backend.server_draft.password, 304.0, true);
                ui.add_space(10.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(
                        ui,
                        if self.backend.editing_server.is_some() {
                            "保存"
                        } else {
                            "添加"
                        },
                    )
                    .clicked()
                    {
                        self.backend.save_server_from_draft();
                    }
                    if secondary_button(ui, "取消").clicked() {
                        self.backend.cancel_server_form();
                    }
                });
            });
    }

    fn render_tunnel_dialog(&mut self, ctx: &Context) {
        if !self.backend.show_tunnel_dialog {
            return;
        }
        let pos = popup_pos(ctx, &mut self.tunnel_pos, Vec2::new(340.0, 228.0));
        egui::Window::new("tunnel_dialog")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .fixed_pos(pos)
            .fixed_size(Vec2::new(340.0, 228.0))
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(17, 22, 30))
                    .stroke(Stroke::new(1.0, TokyoNight::LINE))
                    .corner_radius(4.0)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_width(304.0);
                drag_popup_title_bar(ui, &mut self.tunnel_pos, 304.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("端口隧道")
                            .size(15.0)
                            .color(TokyoNight::FG_STRONG)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if window_button(ui, "x", "关闭").clicked() {
                            self.backend.show_tunnel_dialog = false;
                        }
                    });
                });
                soft_separator(ui);
                let has_tunnel_draft = self.backend.current_tunnel_draft().is_some();
                if has_tunnel_draft {
                    let Some(draft) = self.backend.current_tunnel_draft_mut() else {
                        return;
                    };
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            form_label(ui, "本地端口");
                            dark_text_input(ui, &mut draft.local_port, 88.0, false);
                        });
                        ui.vertical(|ui| {
                            form_label(ui, "远程主机");
                            dark_text_input(ui, &mut draft.remote_host, 128.0, false);
                        });
                        ui.vertical(|ui| {
                            form_label(ui, "远程端口");
                            dark_text_input(ui, &mut draft.remote_port, 72.0, false);
                        });
                    });
                } else {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("请先选择服务器")
                            .size(12.0)
                            .color(TokyoNight::COMMENT),
                    );
                }
                if let Some(detail) = self.backend.current_tunnel_status_detail() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(detail).size(11.0).color(TokyoNight::COMMENT));
                }
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.backend.current_tunnel_active() {
                        if primary_button(ui, "停止").clicked() {
                            self.backend.stop_tunnel();
                        }
                    } else if primary_button(ui, "启动").clicked() {
                        self.backend.start_tunnel();
                    }
                    if secondary_button(ui, "取消").clicked() {
                        self.backend.show_tunnel_dialog = false;
                    }
                });
            });
    }

    fn render_file_editor(&mut self, ctx: &Context) {
        let Some(editor) = self.backend.current_file_editor() else {
            return;
        };
        if !editor.open {
            return;
        }
        let dirty = editor.dirty();
        let loading = editor.loading;
        let saving = editor.saving;
        let title = if dirty {
            format!("{} *", editor.name)
        } else {
            editor.name.clone()
        };
        let status = editor.status.clone();
        let screen = ctx.screen_rect().shrink(12.0);
        let size = Vec2::new(
            760.0_f32.min(screen.width()),
            520.0_f32.min(screen.height()),
        );
        let pos = popup_pos(ctx, &mut self.file_editor_pos, size);

        if ctx.input(|input| input.modifiers.ctrl && input.key_pressed(egui::Key::S)) {
            self.backend.save_open_file_editor();
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.backend.close_file_editor();
            return;
        }

        egui::Window::new("file_editor")
            .collapsible(false)
            .resizable(true)
            .title_bar(false)
            .fixed_pos(pos)
            .fixed_size(size)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(17, 22, 30))
                    .stroke(Stroke::new(1.0, TokyoNight::LINE))
                    .corner_radius(4.0)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                let width = ui.available_width();
                drag_popup_title_bar(ui, &mut self.file_editor_pos, width);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(title)
                            .size(14.0)
                            .color(TokyoNight::FG_STRONG)
                            .strong(),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new(status).size(11.0).color(TokyoNight::COMMENT));
                });
                soft_separator(ui);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let save_label = if saving { "保存中" } else { "保存" };
                    if primary_button(ui, save_label).clicked() && !saving && !loading {
                        self.backend.save_open_file_editor();
                    }
                    if secondary_button(ui, "关闭").clicked() {
                        self.backend.close_file_editor();
                    }
                    ui.label(
                        RichText::new(
                            "Ctrl+S 保存  Ctrl+A 全选  Ctrl+Z 撤销  Ctrl+Y 重做  Esc 关闭",
                        )
                        .size(11.0)
                        .color(TokyoNight::COMMENT),
                    );
                });
                ui.add_space(8.0);
                let editor_height = (ui.available_height() - 4.0).clamp(80.0, 380.0);
                if loading {
                    let editor_width = ui.available_width();
                    Frame::NONE
                        .fill(TokyoNight::INPUT)
                        .stroke(Stroke::new(1.0, TokyoNight::LINE))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(editor_width);
                            ui.set_min_width(editor_width);
                            ui.set_min_height(editor_height);
                            ui.label(
                                RichText::new("正在打开文件...")
                                    .size(12.0)
                                    .color(TokyoNight::COMMENT),
                            );
                        });
                } else if let Some(editor) = self.backend.current_file_editor_mut() {
                    let editor_width = ui.available_width();
                    let file_name = editor.name.clone();
                    let line_count = editor.content.lines().count().max(24);
                    let mut layouter = move |ui: &Ui, text: &str, wrap_width: f32| {
                        let mut job = highlight_editor_text(text, &file_name);
                        job.wrap.max_width = wrap_width;
                        ui.fonts(|fonts| fonts.layout_job(job))
                    };
                    let edit = TextEdit::multiline(&mut editor.content)
                        .font(FontId::new(13.0, FontFamily::Monospace))
                        .text_color(TokyoNight::FG)
                        .desired_width(f32::INFINITY)
                        .desired_rows(line_count)
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .frame(false);
                    Frame::NONE
                        .fill(TokyoNight::INPUT)
                        .stroke(Stroke::new(1.0, TokyoNight::LINE))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(editor_width);
                            ui.set_min_width(editor_width);
                            ui.set_min_height(editor_height);
                            ScrollArea::both()
                                .id_salt("remote_file_editor_scroll")
                                .auto_shrink([false, false])
                                .max_height(editor_height)
                                .show(ui, |ui| {
                                    ui.add_sized(
                                        Vec2::new(ui.available_width().max(900.0), editor_height),
                                        edit,
                                    );
                                });
                        });
                }
            });
    }

    fn render_error_dialog(&mut self, ctx: &Context) {
        let Some(message) = self.backend.error_dialog.clone() else {
            return;
        };
        let size = Vec2::new(340.0, 154.0);
        let pos = popup_pos(ctx, &mut self.error_dialog_pos, size);
        egui::Window::new("error_dialog")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .fixed_pos(pos)
            .fixed_size(size)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(17, 22, 30))
                    .stroke(Stroke::new(1.0, TokyoNight::LINE))
                    .corner_radius(4.0)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_width(312.0);
                drag_popup_title_bar(ui, &mut self.error_dialog_pos, 312.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("操作失败")
                            .size(14.0)
                            .color(TokyoNight::FG_STRONG)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if window_button(ui, "x", "关闭").clicked() {
                            self.backend.error_dialog = None;
                        }
                    });
                });
                soft_separator(ui);
                ui.add_space(4.0);
                ui.label(RichText::new(message).size(12.0).color(TokyoNight::FG));
                ui.add_space(18.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, "确定").clicked() {
                        self.backend.error_dialog = None;
                    }
                });
            });
    }

    fn render_confirm_dialog(&mut self, ctx: &Context) {
        let Some(dialog) = self.backend.confirm_dialog.clone() else {
            return;
        };
        let size = Vec2::new(360.0, 158.0);
        let pos = popup_pos(ctx, &mut self.error_dialog_pos, size);
        egui::Window::new("confirm_dialog")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .fixed_pos(pos)
            .fixed_size(size)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(17, 22, 30))
                    .stroke(Stroke::new(1.0, TokyoNight::LINE))
                    .corner_radius(4.0)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.set_width(332.0);
                drag_popup_title_bar(ui, &mut self.error_dialog_pos, 332.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(dialog.title)
                            .size(14.0)
                            .color(TokyoNight::FG_STRONG)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if window_button(ui, "x", "关闭").clicked() {
                            self.backend.cancel_confirm_dialog();
                        }
                    });
                });
                soft_separator(ui);
                ui.add_space(2.0);
                ui.label(
                    RichText::new(dialog.message)
                        .size(12.0)
                        .color(TokyoNight::FG),
                );
                ui.add_space(18.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, &dialog.confirm_label).clicked() {
                        self.backend.confirm_pending_action();
                    }
                    if secondary_button(ui, "取消").clicked() {
                        self.backend.cancel_confirm_dialog();
                    }
                });
            });
    }

    fn render_custom_context_menus(&mut self, ctx: &Context) {
        self.render_terminal_context_menu(ctx);
        self.render_file_context_menu(ctx);
    }

    fn render_terminal_context_menu(&mut self, ctx: &Context) {
        let Some(menu) = self.terminal_context_menu.clone() else {
            return;
        };
        let mut keep_open = true;
        let pos = clamp_menu_pos(ctx, menu.pos, Vec2::new(88.0, 24.0));
        let response = Area::new(egui::Id::new("terminal_context_menu"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                ui.set_clip_rect(ctx.screen_rect());
                terminal_context_menu(ui, |ui| {
                    if ai_explain_context_menu_row(ui).clicked() {
                        if let Some(text) = menu.selected_text.clone() {
                            self.ai_explanation_anchor = menu.explanation_anchor;
                            self.ai_explanation_dismissed = false;
                            self.backend.clear_ai_explanation_for_current_server();
                            self.backend.start_ai_explanation(text);
                            ctx.request_repaint();
                        } else {
                            self.backend.status_message = "请先选择要解释的终端文本".to_string();
                        }
                        keep_open = false;
                    }
                });
            });
        if clicked_outside_area(ctx, response.response.rect) {
            keep_open = false;
        }
        if !keep_open {
            self.terminal_context_menu = None;
        }
    }

    fn render_file_context_menu(&mut self, ctx: &Context) {
        let Some(menu) = self.file_context_menu.clone() else {
            return;
        };
        let mut keep_open = true;
        let pos = clamp_menu_pos(ctx, menu.pos, Vec2::new(72.0, 48.0));
        let response = Area::new(egui::Id::new("file_context_menu"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                ui.set_clip_rect(ctx.screen_rect());
                file_context_menu(ui, |ui| {
                    if file_context_menu_row(ui, "重命名").clicked() {
                        self.backend.begin_rename_remote_entry(menu.entry.clone());
                        keep_open = false;
                    }
                    if file_context_menu_row(ui, "删除").clicked() {
                        self.backend.request_delete_remote_entry(menu.entry.clone());
                        keep_open = false;
                    }
                });
            });
        if clicked_outside_area(ctx, response.response.rect) {
            keep_open = false;
        }
        if !keep_open {
            self.file_context_menu = None;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.sync_workspaces();
        self.backend.sync_current_ai_projection();
        if self.backend.poll_terminal_events(ctx) {
            ctx.request_repaint();
        }
        if self.backend.poll_deferred_connection_refreshes() {
            ctx.request_repaint();
        }
        if self.backend.has_deferred_connection_refreshes() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        if self.backend.poll_ai_events() {
            ctx.request_repaint();
        }
        if self.backend.poll_ai_explanation_events() {
            ctx.request_repaint();
        }
        if self.backend.poll_tunnel_events() {
            ctx.request_repaint();
        }
        if self.backend.poll_server_status() {
            ctx.request_repaint();
        }
        if self.backend.poll_realtime_server_metrics() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if self
            .current_terminal()
            .is_some_and(|terminal| terminal.connected)
        {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        self.render_title_bar(ctx);
        self.render_status_bar(ctx);
        self.render_shell(ctx);
        self.render_server_sheet(ctx);
        self.render_tunnel_dialog(ctx);
        self.render_ai_settings_window(ctx);
        self.render_file_editor(ctx);
        self.render_custom_context_menus(ctx);
        self.render_confirm_dialog(ctx);
        self.render_error_dialog(ctx);
    }
}

fn apply_tokyo_theme(ctx: &Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = TokyoNight::BG;
    style.visuals.window_fill = TokyoNight::SURFACE1;
    style.visuals.window_stroke = Stroke::NONE;
    style.visuals.popup_shadow = eframe::epaint::Shadow::NONE;
    style.visuals.extreme_bg_color = TokyoNight::BG_DARK;
    style.visuals.faint_bg_color = TokyoNight::SURFACE1;
    style.visuals.widgets.inactive.bg_fill = TokyoNight::SURFACE2;
    style.visuals.widgets.inactive.weak_bg_fill = TokyoNight::INPUT;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, TokyoNight::LINE);
    style.visuals.widgets.hovered.bg_fill = TokyoNight::BG_HL;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, TokyoNight::LINE_HOVER);
    style.visuals.widgets.active.bg_fill = TokyoNight::ACTIVE;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, TokyoNight::BLUE);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TokyoNight::FG);
    style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(88, 166, 255, 38);
    style.visuals.selection.stroke = Stroke::new(1.0, TokyoNight::BLUE);
    style.visuals.hyperlink_color = TokyoNight::CYAN;
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.spacing.menu_margin = Margin::same(0);
    ctx.set_style(style);
}

fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(data) = std::fs::read(r"C:\Windows\Fonts\CascadiaMono.ttf") {
        fonts.font_data.insert(
            "cascadia-mono".into(),
            std::sync::Arc::new(FontData::from_owned(data)),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "cascadia-mono".into());
    } else if let Ok(data) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts.font_data.insert(
            "consolas".into(),
            std::sync::Arc::new(FontData::from_owned(data)),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".into());
    }
    if let Ok(data) = std::fs::read(r"C:\Windows\Fonts\msyh.ttc") {
        fonts.font_data.insert(
            "microsoft-yahei".into(),
            std::sync::Arc::new(FontData::from_owned(data)),
        );
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "microsoft-yahei".into());
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("microsoft-yahei".into());
    }
    ctx.set_fonts(fonts);
}

struct TabChipResponse {
    tab_response: egui::Response,
    close_clicked: bool,
}

fn tab_chip(
    ui: &mut Ui,
    session_index: usize,
    text: &str,
    selected: bool,
    connected: bool,
) -> TabChipResponse {
    let height = 24.0;
    let width = (text.chars().count() as f32 * 7.0 + 50.0).clamp(88.0, 206.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let fill = if selected {
        Color32::from_rgb(24, 30, 42)
    } else if response.hovered() {
        Color32::from_rgb(25, 31, 40)
    } else {
        Color32::from_rgb(20, 25, 33)
    };
    let stroke_color = if selected {
        Color32::from_rgba_unmultiplied(88, 166, 255, 92)
    } else if response.hovered() {
        Color32::from_rgba_unmultiplied(88, 96, 112, 78)
    } else {
        Color32::from_rgba_unmultiplied(88, 96, 112, 42)
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    ui.painter().rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, stroke_color),
        egui::StrokeKind::Outside,
    );

    let dot_center = egui::pos2(rect.left() + 12.0, rect.center().y);
    let dot_color = if connected {
        TokyoNight::GREEN
    } else {
        TokyoNight::MUTED
    };
    ui.painter()
        .circle_stroke(dot_center, 3.0, Stroke::new(1.1, dot_color));

    ui.painter().text(
        egui::pos2(rect.left() + 22.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.0),
        if selected {
            TokyoNight::FG_STRONG
        } else {
            TokyoNight::COMMENT
        },
    );

    let close_rect = Rect::from_center_size(
        egui::pos2(rect.right() - 12.0, rect.center().y),
        Vec2::new(16.0, 16.0),
    );
    let close_id = ui.id().with(("close_terminal_session", session_index));
    let close_response = ui.interact(close_rect, close_id, Sense::click());
    let close_color = if close_response.hovered() {
        Color32::from_rgb(218, 225, 236)
    } else {
        TokyoNight::COMMENT
    };
    let close_stroke = Stroke::new(1.15, close_color);
    let center = close_rect.center();
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 3.3, center.y - 3.3),
            egui::pos2(center.x + 3.3, center.y + 3.3),
        ],
        close_stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x + 3.3, center.y - 3.3),
            egui::pos2(center.x - 3.3, center.y + 3.3),
        ],
        close_stroke,
    );
    TabChipResponse {
        tab_response: response,
        close_clicked: close_response.clicked(),
    }
}

fn session_add_button(ui: &mut Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(24.0, 24.0), Sense::click());
    let color = if response.hovered() {
        TokyoNight::FG_STRONG
    } else {
        TokyoNight::COMMENT
    };
    let stroke = Stroke::new(1.2, color);
    let center = rect.center();
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 4.5, center.y),
            egui::pos2(center.x + 4.5, center.y),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x, center.y - 4.5),
            egui::pos2(center.x, center.y + 4.5),
        ],
        stroke,
    );
    response.on_hover_text("新建会话")
}

fn icon_button(ui: &mut Ui, text: &str, tooltip: &str) -> egui::Response {
    ui.add_sized(
        [36.0, 36.0],
        Button::new(RichText::new(text).size(13.0)).frame(false),
    )
    .on_hover_text(tooltip)
}

fn window_button(ui: &mut Ui, text: &str, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(36.0, 30.0), Sense::click());
    let hovered = response.hovered();
    let color = if hovered {
        if text == "x" {
            Color32::from_rgb(238, 96, 94)
        } else {
            Color32::from_rgb(218, 225, 236)
        }
    } else {
        Color32::from_rgb(158, 168, 180)
    };
    let stroke = Stroke::new(if hovered { 1.25 } else { 1.05 }, color);
    let center = rect.center();
    match text {
        "-" => {
            ui.painter().line_segment(
                [
                    egui::pos2(center.x - 4.8, center.y + 0.5),
                    egui::pos2(center.x + 4.8, center.y + 0.5),
                ],
                stroke,
            );
        }
        "[]" => {
            let icon = Rect::from_center_size(center, Vec2::new(8.8, 8.8));
            ui.painter()
                .rect_stroke(icon, 0.0, stroke, egui::StrokeKind::Outside);
        }
        "x" => {
            ui.painter().line_segment(
                [
                    egui::pos2(center.x - 4.6, center.y - 4.6),
                    egui::pos2(center.x + 4.6, center.y + 4.6),
                ],
                stroke,
            );
            ui.painter().line_segment(
                [
                    egui::pos2(center.x + 4.6, center.y - 4.6),
                    egui::pos2(center.x - 4.6, center.y + 4.6),
                ],
                stroke,
            );
        }
        _ => {
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(13.0),
                color,
            );
        }
    }
    response.on_hover_text(tooltip)
}

fn compact_transfer_name(name: &str) -> String {
    const MAX_CHARS: usize = 16;
    if name.chars().count() <= MAX_CHARS {
        return name.to_string();
    }
    let head: String = name.chars().take(10).collect();
    let tail: String = name
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{head}..{tail}")
}

fn ellipsize_end(text: &str, max_chars: usize) -> String {
    if max_chars <= 3 {
        return text.chars().take(max_chars).collect();
    }
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        format!(
            "{}...",
            text.chars().take(max_chars - 3).collect::<String>()
        )
    }
}

fn ellipsize_middle(text: &str, max_chars: usize) -> String {
    if max_chars <= 5 {
        return ellipsize_end(text, max_chars);
    }
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let head_count = (max_chars - 3) / 2;
        let tail_count = max_chars - 3 - head_count;
        let head: String = text.chars().take(head_count).collect();
        let tail: String = text
            .chars()
            .rev()
            .take(tail_count)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("{head}...{tail}")
    }
}

fn add_server_button(ui: &mut Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(40.0, 30.0), Sense::click());
    let color = if response.hovered() {
        TokyoNight::BLUE
    } else {
        TokyoNight::FG_STRONG
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "+",
        egui::FontId::proportional(18.0),
        color,
    );
    response.on_hover_text("添加服务器")
}

fn refresh_glyph_button(ui: &mut Ui, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(28.0, 24.0), Sense::click());
    let color = if response.hovered() {
        TokyoNight::FG_STRONG
    } else {
        TokyoNight::COMMENT
    };
    paint_refresh_tool(ui, rect.center(), color);
    response.on_hover_text(tooltip)
}

fn server_action_button(ui: &mut Ui, text: &str, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
    let color = if response.hovered() {
        if text == "x" {
            Color32::from_rgb(238, 96, 94)
        } else {
            TokyoNight::FG_STRONG
        }
    } else {
        TokyoNight::COMMENT
    };
    match text {
        ">" => paint_connect_tool(ui, rect.center(), color),
        "x" => paint_server_delete_tool(ui, rect.center(), color),
        "e" => paint_edit_tool(ui, rect.center(), color),
        _ => {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                text,
                egui::FontId::proportional(12.0),
                color,
            );
        }
    }
    response.on_hover_text(tooltip)
}

fn paint_connect_tool(ui: &mut Ui, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.25, color);
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 5.0, center.y),
            egui::pos2(center.x + 4.0, center.y),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x + 1.0, center.y - 4.0),
            egui::pos2(center.x + 5.0, center.y),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x + 1.0, center.y + 4.0),
            egui::pos2(center.x + 5.0, center.y),
        ],
        stroke,
    );
}

fn paint_server_delete_tool(ui: &mut Ui, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 4.2, center.y - 4.2),
            egui::pos2(center.x + 4.2, center.y + 4.2),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x + 4.2, center.y - 4.2),
            egui::pos2(center.x - 4.2, center.y + 4.2),
        ],
        stroke,
    );
}

fn paint_edit_tool(ui: &mut Ui, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.2, color);
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 4.5, center.y + 4.0),
            egui::pos2(center.x + 3.5, center.y - 4.0),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x + 1.0, center.y - 5.0),
            egui::pos2(center.x + 4.5, center.y - 1.5),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 5.0, center.y + 5.0),
            egui::pos2(center.x - 1.8, center.y + 4.2),
        ],
        stroke,
    );
}

fn form_label(ui: &mut Ui, text: &str) {
    ui.add_space(2.0);
    ui.label(RichText::new(text).size(11.5).color(TokyoNight::COMMENT));
}

fn metric_bar(ui: &mut Ui, label: &str, value: Option<f32>) {
    let Some(value) = value else {
        return;
    };
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 17.0), Sense::hover());
    let label_width = 34.0;
    let value_width = 38.0;
    let bar_rect = Rect::from_min_max(
        egui::pos2(rect.min.x + label_width, rect.center().y - 2.0),
        egui::pos2(rect.max.x - value_width, rect.center().y + 2.0),
    );
    let fill_width = bar_rect.width() * (value / 100.0).clamp(0.0, 1.0);
    let fill_rect = Rect::from_min_size(bar_rect.min, Vec2::new(fill_width, bar_rect.height()));
    ui.painter().text(
        egui::pos2(rect.min.x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(10.5),
        TokyoNight::COMMENT,
    );
    ui.painter()
        .rect_filled(bar_rect, 2.0, Color32::from_rgb(28, 34, 45));
    ui.painter()
        .rect_filled(fill_rect, 2.0, Color32::from_rgb(72, 111, 158));
    ui.painter().text(
        egui::pos2(rect.max.x, rect.center().y),
        Align2::RIGHT_CENTER,
        format!("{value:.0}%"),
        egui::FontId::monospace(10.0),
        TokyoNight::FG,
    );
}

fn compact_pair(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(10.5).color(TokyoNight::COMMENT));
        ui.label(
            RichText::new(value)
                .size(10.5)
                .color(TokyoNight::FG)
                .monospace(),
        );
    });
}

fn highlight_editor_text(text: &str, file_name: &str) -> LayoutJob {
    let language = SyntaxLanguage::from_file_name(file_name, text);
    let font_id = FontId::new(13.0, FontFamily::Monospace);
    let mut job = LayoutJob::default();
    for line in text.split_inclusive('\n') {
        highlight_line(&mut job, line, language, &font_id);
    }
    job
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SyntaxLanguage {
    Plain,
    Shell,
    RustLike,
    Config,
    Json,
}

impl SyntaxLanguage {
    fn from_file_name(file_name: &str, text: &str) -> Self {
        let lower = file_name.to_ascii_lowercase();
        let extension = lower.rsplit_once('.').map(|(_, extension)| extension);
        match extension {
            Some("sh" | "bash" | "zsh" | "service" | "env") => Self::Shell,
            Some(
                "rs" | "js" | "ts" | "tsx" | "jsx" | "go" | "java" | "c" | "h" | "cpp" | "hpp"
                | "py",
            ) => Self::RustLike,
            Some("json") => Self::Json,
            Some("toml" | "yaml" | "yml" | "ini" | "conf" | "cfg" | "properties") => Self::Config,
            _ if text.trim_start().starts_with('{') || text.trim_start().starts_with('[') => {
                Self::Json
            }
            _ => Self::Plain,
        }
    }

    fn line_comment_prefix(self) -> Option<&'static str> {
        match self {
            Self::Shell | Self::Config => Some("#"),
            Self::RustLike => Some("//"),
            Self::Plain | Self::Json => None,
        }
    }
}

fn highlight_line(job: &mut LayoutJob, line: &str, language: SyntaxLanguage, font_id: &FontId) {
    if let Some(prefix) = language.line_comment_prefix() {
        if let Some(index) = line.find(prefix) {
            highlight_code_span(job, &line[..index], language, font_id);
            append_highlight(
                job,
                &line[index..],
                font_id,
                Color32::from_rgb(96, 118, 145),
            );
            return;
        }
    }
    highlight_code_span(job, line, language, font_id);
}

fn highlight_code_span(
    job: &mut LayoutJob,
    text: &str,
    language: SyntaxLanguage,
    font_id: &FontId,
) {
    let mut chars = text.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            let mut end = start + ch.len_utf8();
            let mut escaped = false;
            for (index, next) in chars.by_ref() {
                end = index + next.len_utf8();
                if escaped {
                    escaped = false;
                    continue;
                }
                if next == '\\' {
                    escaped = true;
                    continue;
                }
                if next == quote {
                    break;
                }
            }
            append_highlight(
                job,
                &text[start..end],
                font_id,
                Color32::from_rgb(158, 206, 106),
            );
        } else if is_identifier_start(ch) {
            let mut end = start + ch.len_utf8();
            while let Some((index, next)) = chars.peek().copied() {
                if !is_identifier_continue(next) {
                    break;
                }
                chars.next();
                end = index + next.len_utf8();
            }
            let word = &text[start..end];
            let color = if is_keyword(word, language) {
                Color32::from_rgb(122, 162, 247)
            } else if matches!(language, SyntaxLanguage::Config | SyntaxLanguage::Json)
                && chars.peek().is_some_and(|(_, next)| *next == ':')
            {
                Color32::from_rgb(224, 175, 104)
            } else {
                TokyoNight::FG
            };
            append_highlight(job, word, font_id, color);
        } else if ch.is_ascii_digit() {
            let mut end = start + ch.len_utf8();
            while let Some((index, next)) = chars.peek().copied() {
                if !(next.is_ascii_hexdigit() || matches!(next, '.' | '_' | 'x' | 'X')) {
                    break;
                }
                chars.next();
                end = index + next.len_utf8();
            }
            append_highlight(
                job,
                &text[start..end],
                font_id,
                Color32::from_rgb(255, 158, 100),
            );
        } else {
            let end = start + ch.len_utf8();
            let color = if matches!(
                ch,
                '{' | '}' | '[' | ']' | '(' | ')' | ':' | '=' | '<' | '>' | '/' | '|'
            ) {
                Color32::from_rgb(187, 154, 247)
            } else {
                TokyoNight::FG
            };
            append_highlight(job, &text[start..end], font_id, color);
        }
    }
}

fn append_highlight(job: &mut LayoutJob, text: &str, font_id: &FontId, color: Color32) {
    if text.is_empty() {
        return;
    }
    job.append(text, 0.0, TextFormat::simple(font_id.clone(), color));
}

fn is_identifier_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

fn is_identifier_continue(ch: char) -> bool {
    ch == '_' || ch == '-' || ch.is_ascii_alphanumeric()
}

fn is_keyword(word: &str, language: SyntaxLanguage) -> bool {
    match language {
        SyntaxLanguage::Shell => matches!(
            word,
            "if" | "then"
                | "else"
                | "elif"
                | "fi"
                | "for"
                | "while"
                | "do"
                | "done"
                | "case"
                | "esac"
                | "function"
                | "export"
                | "local"
                | "readonly"
                | "set"
                | "unset"
        ),
        SyntaxLanguage::RustLike => matches!(
            word,
            "as" | "async"
                | "await"
                | "break"
                | "case"
                | "catch"
                | "class"
                | "const"
                | "continue"
                | "def"
                | "else"
                | "enum"
                | "false"
                | "fn"
                | "for"
                | "from"
                | "function"
                | "if"
                | "impl"
                | "import"
                | "in"
                | "let"
                | "loop"
                | "match"
                | "mod"
                | "mut"
                | "new"
                | "none"
                | "null"
                | "pub"
                | "return"
                | "self"
                | "static"
                | "struct"
                | "super"
                | "this"
                | "throw"
                | "trait"
                | "true"
                | "try"
                | "type"
                | "use"
                | "var"
                | "while"
        ),
        SyntaxLanguage::Config | SyntaxLanguage::Json => matches!(word, "true" | "false" | "null"),
        SyntaxLanguage::Plain => false,
    }
}

fn format_rate(bytes_per_sec: f32) -> String {
    const KB: f32 = 1024.0;
    const MB: f32 = KB * 1024.0;
    const GB: f32 = MB * 1024.0;
    if bytes_per_sec >= GB {
        format!("{:.1} GB/s", bytes_per_sec / GB)
    } else if bytes_per_sec >= MB {
        format!("{:.1} MB/s", bytes_per_sec / MB)
    } else if bytes_per_sec >= KB {
        format!("{:.1} KB/s", bytes_per_sec / KB)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

fn popup_pos(ctx: &Context, stored: &mut Option<Pos2>, size: Vec2) -> Pos2 {
    let pos = stored.get_or_insert_with(|| {
        let rect = ctx.screen_rect();
        Pos2::new(
            rect.center().x - size.x * 0.5,
            rect.center().y - size.y * 0.5,
        )
    });
    *pos = clamp_popup_pos(ctx, *pos, size);
    *pos
}

fn clamp_popup_pos(ctx: &Context, pos: Pos2, size: Vec2) -> Pos2 {
    let rect = ctx.screen_rect().shrink(8.0);
    let max_x = (rect.right() - size.x).max(rect.left());
    let max_y = (rect.bottom() - size.y).max(rect.top());
    Pos2::new(
        pos.x.clamp(rect.left(), max_x),
        pos.y.clamp(rect.top(), max_y),
    )
}

fn clamp_menu_pos(ctx: &Context, pos: Pos2, size: Vec2) -> Pos2 {
    let rect = ctx.screen_rect().shrink(2.0);
    let max_x = (rect.right() - size.x).max(rect.left());
    let max_y = (rect.bottom() - size.y).max(rect.top());
    Pos2::new(
        pos.x.clamp(rect.left(), max_x),
        pos.y.clamp(rect.top(), max_y),
    )
}

fn clicked_outside_area(ctx: &Context, rect: Rect) -> bool {
    ctx.input(|input| input.pointer.any_pressed())
        && ctx
            .pointer_latest_pos()
            .is_some_and(|pointer| !rect.expand(1.0).contains(pointer))
}

fn drag_popup_title_bar(ui: &mut Ui, stored: &mut Option<Pos2>, width: f32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 8.0), Sense::drag());
    if response.dragged() {
        let delta = ui.input(|input| input.pointer.delta());
        if let Some(pos) = stored {
            pos.x += delta.x;
            pos.y += delta.y;
            let window_size = ui
                .ctx()
                .memory(|memory| memory.area_rect(ui.layer_id().id))
                .map(|rect| rect.size())
                .unwrap_or_else(|| Vec2::new(width, 32.0));
            *pos = clamp_popup_pos(ui.ctx(), *pos, window_size);
        }
    }
    ui.painter().rect_filled(rect, 0.0, Color32::TRANSPARENT);
}

fn dark_text_input(ui: &mut Ui, text: &mut String, width: f32, password: bool) -> egui::Response {
    let edit = TextEdit::singleline(text)
        .desired_width(width)
        .text_color(TokyoNight::FG_STRONG)
        .background_color(TokyoNight::INPUT)
        .password(password);
    ui.add_sized([width, 28.0], edit)
}
fn dark_dropdown_button_colored(
    ui: &mut Ui,
    text: &str,
    width: f32,
    text_color: Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    let stroke = if response.hovered() {
        Stroke::new(1.0, TokyoNight::BLUE)
    } else {
        Stroke::new(1.0, TokyoNight::LINE)
    };
    ui.painter()
        .rect_filled(rect, 3.0, Color32::from_rgb(13, 17, 23));
    ui.painter()
        .rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Outside);
    ui.painter().text(
        egui::pos2(rect.min.x + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(12.0),
        text_color,
    );
    ui.painter().text(
        egui::pos2(rect.max.x - 12.0, rect.center().y),
        Align2::CENTER_CENTER,
        "v",
        egui::FontId::proportional(13.0),
        TokyoNight::COMMENT,
    );
    response
}

fn dark_dropdown_item(ui: &mut Ui, text: &str, selected: bool, width: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    let fill = if selected {
        Color32::from_rgb(22, 32, 48)
    } else if response.hovered() {
        Color32::from_rgb(18, 24, 34)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 2.0, fill);
    ui.painter().text(
        egui::pos2(rect.min.x + 7.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(12.0),
        if selected {
            TokyoNight::BLUE
        } else {
            TokyoNight::FG
        },
    );
    response
}

fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add_sized(
        [64.0, 28.0],
        Button::new(RichText::new(text).size(12.0).color(TokyoNight::FG_STRONG))
            .fill(Color32::from_rgb(35, 70, 120))
            .stroke(Stroke::new(1.0, Color32::from_rgb(72, 112, 170))),
    )
}

fn secondary_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add_sized(
        [64.0, 28.0],
        Button::new(RichText::new(text).size(12.0).color(TokyoNight::COMMENT))
            .fill(TokyoNight::SURFACE2)
            .stroke(Stroke::new(1.0, TokyoNight::LINE)),
    )
}

fn soft_separator(ui: &mut Ui) {
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, Color32::from_rgb(35, 43, 55));
    ui.add_space(8.0);
}

fn resizable_file_table_header(
    ui: &mut Ui,
    text: &str,
    index: usize,
    columns: &mut FileTableColumns,
) {
    let width = columns.widths[index];
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 27.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, FileManagerLight::HEADER);
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x, rect.max.y),
            egui::pos2(rect.max.x, rect.max.y),
        ],
        Stroke::new(1.0, FileManagerLight::BORDER),
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(13.0),
        FileManagerLight::TEXT,
    );
    if index < 5 {
        let splitter_rect = Rect::from_min_max(
            egui::pos2(rect.max.x - 3.0, rect.min.y),
            egui::pos2(rect.max.x + 3.0, rect.max.y),
        );
        let response = ui.interact(
            splitter_rect,
            ui.id().with(("file_col_split", index)),
            Sense::click_and_drag(),
        );
        let color = if response.dragged() || response.hovered() {
            Color32::from_rgb(92, 103, 118)
        } else {
            FileManagerLight::BORDER
        };
        ui.painter().line_segment(
            [
                egui::pos2(rect.max.x, rect.min.y),
                egui::pos2(rect.max.x, rect.max.y),
            ],
            Stroke::new(1.0, color),
        );
        if response.dragged() {
            let delta_x = ui.input(|input| input.pointer.delta().x);
            columns.drag_splitter(index, delta_x);
            ui.ctx().request_repaint();
        }
    }
}

fn file_table_cell_light(
    ui: &mut Ui,
    text: impl Into<String>,
    width: f32,
    row_index: usize,
    primary: bool,
    selected: bool,
) -> egui::Response {
    let text = text.into();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 27.0), Sense::click());
    let fill = if selected {
        FileManagerLight::ROW_SELECTED
    } else if response.hovered() {
        FileManagerLight::ROW_HOVER
    } else if row_index.is_multiple_of(2) {
        FileManagerLight::BG
    } else {
        FileManagerLight::ROW_ALT
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x, rect.max.y),
            egui::pos2(rect.max.x, rect.max.y),
        ],
        Stroke::new(1.0, Color32::from_rgb(28, 35, 45)),
    );
    let text_pos = egui::pos2(
        rect.min.x + if primary { 8.0 } else { 10.0 },
        rect.center().y,
    );
    let clip_rect = rect.shrink2(Vec2::new(6.0, 0.0));
    ui.painter().with_clip_rect(clip_rect).text(
        text_pos,
        Align2::LEFT_CENTER,
        ellipsize_end(
            &text,
            ((clip_rect.width() - 4.0) / 7.0).floor().max(1.0) as usize,
        ),
        egui::FontId::proportional(12.5),
        FileManagerLight::TEXT,
    );
    response
}

enum FileToolIcon {
    NewFolder,
    Upload,
    Download,
    Delete,
    Refresh,
    Parent,
}

fn file_toolbar_icon_button(ui: &mut Ui, icon: FileToolIcon, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
    let color = if response.hovered() {
        TokyoNight::BLUE
    } else {
        FileManagerLight::ICON
    };
    if response.hovered() {
        ui.painter()
            .rect_filled(rect.shrink(1.0), 2.0, Color32::from_rgb(24, 30, 40));
    }
    match icon {
        FileToolIcon::NewFolder => paint_new_folder_tool(ui, rect.center(), color),
        FileToolIcon::Upload => paint_transfer_tool(ui, rect.center(), color, true),
        FileToolIcon::Download => paint_transfer_tool(ui, rect.center(), color, false),
        FileToolIcon::Delete => paint_delete_tool(ui, rect.center(), color),
        FileToolIcon::Refresh => paint_refresh_tool(ui, rect.center(), color),
        FileToolIcon::Parent => paint_parent_tool(ui, rect.center(), color),
    }
    response.on_hover_text(tooltip)
}

fn file_tree_row_v3(
    ui: &mut Ui,
    expander: &str,
    text: &str,
    selected: bool,
    depth: usize,
) -> egui::Response {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click());
    let fill = if selected {
        FileManagerLight::ROW_SELECTED
    } else if response.hovered() {
        FileManagerLight::ROW_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    let indent = depth as f32 * 24.0;
    ui.painter().text(
        egui::pos2(rect.min.x + 4.0 + indent, rect.center().y),
        Align2::LEFT_CENTER,
        expander,
        egui::FontId::proportional(12.0),
        FileManagerLight::ICON,
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 28.0 + indent, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(12.5),
        FileManagerLight::TEXT,
    );
    response
}

fn file_table_name_cell_v3(
    ui: &mut Ui,
    name: &str,
    width: f32,
    row_index: usize,
    is_dir: bool,
    selected: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 27.0), Sense::click());
    let fill = if selected {
        FileManagerLight::ROW_SELECTED
    } else if response.hovered() {
        FileManagerLight::ROW_HOVER
    } else if row_index.is_multiple_of(2) {
        FileManagerLight::BG
    } else {
        FileManagerLight::ROW_ALT
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x, rect.max.y),
            egui::pos2(rect.max.x, rect.max.y),
        ],
        Stroke::new(1.0, Color32::from_rgb(28, 35, 45)),
    );
    let icon_pos = egui::pos2(rect.min.x + 8.0, rect.center().y - 6.0);
    if is_dir {
        paint_folder_icon(ui, icon_pos);
    } else {
        paint_file_icon(ui, icon_pos);
    }
    let text_rect = Rect::from_min_max(
        egui::pos2(rect.min.x + 38.0, rect.min.y),
        egui::pos2(rect.max.x - 6.0, rect.max.y),
    );
    ui.painter().with_clip_rect(text_rect).text(
        egui::pos2(text_rect.min.x, rect.center().y),
        Align2::LEFT_CENTER,
        ellipsize_end(name, (text_rect.width() / 7.0).floor().max(1.0) as usize),
        egui::FontId::proportional(12.5),
        FileManagerLight::TEXT,
    );
    response
}

fn file_parent_row_cell_v3(ui: &mut Ui, width: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 27.0), Sense::click());
    let fill = if response.hovered() {
        FileManagerLight::ROW_HOVER
    } else {
        FileManagerLight::BG
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x, rect.max.y),
            egui::pos2(rect.max.x, rect.max.y),
        ],
        Stroke::new(1.0, Color32::from_rgb(28, 35, 45)),
    );
    paint_folder_icon(ui, egui::pos2(rect.min.x + 8.0, rect.center().y - 6.0));
    ui.painter().text(
        egui::pos2(rect.min.x + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        "..",
        egui::FontId::proportional(12.5),
        FileManagerLight::TEXT,
    );
    response
}

fn file_new_dir_row_cell_v3(ui: &mut Ui, value: &mut String, width: f32) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 27.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, FileManagerLight::ROW_SELECTED);
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x, rect.max.y),
            egui::pos2(rect.max.x, rect.max.y),
        ],
        Stroke::new(1.0, Color32::from_rgb(28, 35, 45)),
    );
    paint_folder_icon(ui, egui::pos2(rect.min.x + 8.0, rect.center().y - 6.0));
    let input_rect = Rect::from_min_max(
        egui::pos2(rect.min.x + 36.0, rect.min.y + 3.0),
        egui::pos2(rect.max.x - 8.0, rect.max.y - 3.0),
    );
    ui.allocate_new_ui(UiBuilder::new().max_rect(input_rect), |ui| {
        ui.add_sized(
            [input_rect.width(), input_rect.height()],
            TextEdit::singleline(value)
                .desired_width(input_rect.width())
                .font(egui::TextStyle::Small)
                .text_color(FileManagerLight::TEXT)
                .background_color(Color32::from_rgb(11, 15, 21))
                .hint_text("新建文件夹"),
        )
    })
    .inner
}

fn file_rename_row_cell_v3(
    ui: &mut Ui,
    value: &mut String,
    width: f32,
    row_index: usize,
    is_dir: bool,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 27.0), Sense::hover());
    let fill = if row_index.is_multiple_of(2) {
        FileManagerLight::ROW_SELECTED
    } else {
        Color32::from_rgb(18, 27, 40)
    };
    ui.painter().rect_filled(rect, 0.0, fill);
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x, rect.max.y),
            egui::pos2(rect.max.x, rect.max.y),
        ],
        Stroke::new(1.0, Color32::from_rgb(28, 35, 45)),
    );
    if is_dir {
        paint_folder_icon(ui, egui::pos2(rect.min.x + 8.0, rect.center().y - 6.0));
    } else {
        paint_file_icon(ui, egui::pos2(rect.min.x + 8.0, rect.center().y - 6.0));
    }
    let input_rect = Rect::from_min_max(
        egui::pos2(rect.min.x + 36.0, rect.min.y + 3.0),
        egui::pos2(rect.max.x - 8.0, rect.max.y - 3.0),
    );
    ui.allocate_new_ui(UiBuilder::new().max_rect(input_rect), |ui| {
        ui.add_sized(
            [input_rect.width(), input_rect.height()],
            TextEdit::singleline(value)
                .desired_width(input_rect.width())
                .font(egui::TextStyle::Small)
                .text_color(FileManagerLight::TEXT)
                .background_color(Color32::from_rgb(11, 15, 21)),
        )
    })
    .inner
}

fn file_new_dir_actions_cell_v3(ui: &mut Ui, width: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 27.0), Sense::click());
    ui.painter()
        .rect_filled(rect, 0.0, FileManagerLight::ROW_SELECTED);
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x, rect.max.y),
            egui::pos2(rect.max.x, rect.max.y),
        ],
        Stroke::new(1.0, Color32::from_rgb(28, 35, 45)),
    );
    paint_check_tool(
        ui,
        egui::pos2(rect.min.x + 18.0, rect.center().y),
        FileManagerLight::ICON,
    );
    response
}

fn file_context_menu(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .fill(Color32::from_rgb(17, 22, 30))
        .corner_radius(3.0)
        .inner_margin(Margin::symmetric(2, 2))
        .show(ui, |ui| {
            ui.set_min_width(68.0);
            add_contents(ui);
        });
}

fn file_context_menu_row(ui: &mut Ui, text: &str) -> egui::Response {
    let width = ui.available_width().max(64.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click());
    let fill = if response.hovered() {
        FileManagerLight::ROW_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::new(12.0, FontFamily::Proportional),
        FileManagerLight::TEXT,
    );
    response
}

fn terminal_context_menu(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .fill(Color32::from_rgb(17, 22, 30))
        .corner_radius(3.0)
        .inner_margin(Margin::symmetric(1, 1))
        .show(ui, |ui| {
            ui.set_width(88.0);
            add_contents(ui);
        });
}

fn ai_explain_context_menu_row(ui: &mut Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(86.0, 22.0), Sense::click());
    let fill = if response.hovered() {
        Color32::from_rgb(24, 30, 40)
    } else {
        Color32::TRANSPARENT
    };
    let color = if response.hovered() {
        TokyoNight::FG_STRONG
    } else {
        TokyoNight::FG
    };
    ui.painter().rect_filled(rect, 2.0, fill);
    paint_robot_tool(
        ui,
        egui::pos2(rect.min.x + 13.0, rect.center().y),
        if response.hovered() {
            TokyoNight::BLUE
        } else {
            TokyoNight::COMMENT
        },
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 27.0, rect.center().y),
        Align2::LEFT_CENTER,
        "解释",
        FontId::new(12.0, FontFamily::Proportional),
        color,
    );
    response
}

fn ai_terminal_panel_rect(bounds: Rect, width: f32, height: f32) -> Rect {
    Rect::from_min_size(
        egui::pos2(bounds.min.x + 14.0, bounds.max.y - height - 7.0),
        Vec2::new(width, height),
    )
}

fn compact_inline_text(text: &str, max_chars: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= max_chars {
        text
    } else {
        format!(
            "{}...",
            text.chars()
                .take(max_chars.saturating_sub(3))
                .collect::<String>()
        )
    }
}

fn ai_explanation_tip_height(text: &str, width: f32) -> f32 {
    let content_width = (width - 36.0).max(110.0);
    let chars_per_line = (content_width / 6.6).floor().max(18.0) as usize;
    let visual_lines: usize = text
        .lines()
        .map(|line| line.chars().count().max(1).div_ceil(chars_per_line))
        .sum::<usize>()
        .max(1);
    (28.0 + visual_lines as f32 * 16.0).clamp(44.0, 210.0)
}

fn strip_risk_prefix(text: &str) -> String {
    let mut value = text.trim();
    for prefix in [
        "低风险：",
        "中风险：",
        "高风险：",
        "低风险:",
        "中风险:",
        "高风险:",
    ] {
        if let Some(stripped) = value.strip_prefix(prefix) {
            value = stripped.trim();
            break;
        }
    }
    value.to_string()
}

fn paint_folder_icon(ui: &mut Ui, pos: Pos2) {
    let painter = ui.painter();
    let tab = Rect::from_min_size(pos + Vec2::new(1.0, 1.0), Vec2::new(8.0, 4.0));
    let body = Rect::from_min_size(pos + Vec2::new(0.0, 4.5), Vec2::new(19.0, 12.0));
    painter.rect_filled(tab, 1.0, Color32::from_rgb(166, 122, 52));
    painter.rect_filled(body, 1.5, Color32::from_rgb(195, 142, 62));
    painter.rect_stroke(
        body,
        1.5,
        Stroke::new(1.0, Color32::from_rgb(112, 86, 46)),
        egui::StrokeKind::Outside,
    );
}

fn paint_file_icon(ui: &mut Ui, pos: Pos2) {
    let painter = ui.painter();
    let body = Rect::from_min_size(pos + Vec2::new(2.0, 0.0), Vec2::new(14.0, 17.0));
    painter.rect_filled(body, 0.5, Color32::from_rgb(24, 30, 40));
    painter.rect_stroke(
        body,
        0.5,
        Stroke::new(1.0, Color32::from_rgb(115, 125, 138)),
        egui::StrokeKind::Outside,
    );
    painter.line_segment(
        [
            egui::pos2(body.max.x - 5.0, body.min.y),
            egui::pos2(body.max.x, body.min.y + 5.0),
        ],
        Stroke::new(1.0, Color32::from_rgb(115, 125, 138)),
    );
}

fn paint_new_folder_tool(ui: &mut Ui, center: Pos2, color: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.45, color);
    let left = center.x - 8.0;
    let top = center.y - 6.0;
    let right = center.x + 8.0;
    let bottom = center.y + 6.5;
    let mid = center.y - 2.0;
    painter.line_segment(
        [egui::pos2(left, top + 2.0), egui::pos2(left, bottom)],
        stroke,
    );
    painter.line_segment(
        [egui::pos2(left, bottom), egui::pos2(right, bottom)],
        stroke,
    );
    painter.line_segment([egui::pos2(right, bottom), egui::pos2(right, mid)], stroke);
    painter.line_segment(
        [egui::pos2(right, mid), egui::pos2(center.x - 1.0, mid)],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - 1.0, mid),
            egui::pos2(center.x - 3.0, top + 1.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - 3.0, top + 1.0),
            egui::pos2(left, top + 1.0),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x + 3.5, center.y - 7.0),
            egui::pos2(center.x + 3.5, center.y - 1.0),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x + 0.5, center.y - 4.0),
            egui::pos2(center.x + 6.5, center.y - 4.0),
        ],
        stroke,
    );
}

fn paint_transfer_tool(ui: &mut Ui, center: Pos2, color: Color32, upload: bool) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.45, color);
    let tray_y = center.y + 6.0;
    painter.line_segment(
        [
            egui::pos2(center.x - 7.0, tray_y),
            egui::pos2(center.x + 7.0, tray_y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - 7.0, tray_y),
            egui::pos2(center.x - 7.0, tray_y - 4.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x + 7.0, tray_y),
            egui::pos2(center.x + 7.0, tray_y - 4.0),
        ],
        stroke,
    );
    let top = if upload {
        center.y - 8.0
    } else {
        center.y - 4.0
    };
    let bottom = if upload {
        center.y + 3.0
    } else {
        center.y + 7.0
    };
    painter.line_segment(
        [egui::pos2(center.x, top), egui::pos2(center.x, bottom)],
        stroke,
    );
    if upload {
        painter.line_segment(
            [
                egui::pos2(center.x, top),
                egui::pos2(center.x - 5.0, top + 5.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x, top),
                egui::pos2(center.x + 5.0, top + 5.0),
            ],
            stroke,
        );
    } else {
        painter.line_segment(
            [
                egui::pos2(center.x, bottom),
                egui::pos2(center.x - 5.0, bottom - 5.0),
            ],
            stroke,
        );
        painter.line_segment(
            [
                egui::pos2(center.x, bottom),
                egui::pos2(center.x + 5.0, bottom - 5.0),
            ],
            stroke,
        );
    }
}

fn paint_delete_tool(ui: &mut Ui, center: Pos2, color: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.45, color);
    painter.line_segment(
        [
            egui::pos2(center.x - 7.0, center.y - 5.0),
            egui::pos2(center.x + 7.0, center.y - 5.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - 3.0, center.y - 8.0),
            egui::pos2(center.x + 3.0, center.y - 8.0),
        ],
        stroke,
    );
    let body = Rect::from_min_max(
        egui::pos2(center.x - 5.5, center.y - 3.0),
        egui::pos2(center.x + 5.5, center.y + 8.0),
    );
    painter.rect_stroke(body, 1.0, stroke, egui::StrokeKind::Outside);
    painter.line_segment(
        [
            egui::pos2(center.x - 2.0, center.y),
            egui::pos2(center.x - 2.0, center.y + 5.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x + 2.0, center.y),
            egui::pos2(center.x + 2.0, center.y + 5.0),
        ],
        stroke,
    );
}

fn paint_check_tool(ui: &mut Ui, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.45, color);
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 6.0, center.y),
            egui::pos2(center.x - 1.5, center.y + 5.0),
        ],
        stroke,
    );
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 1.5, center.y + 5.0),
            egui::pos2(center.x + 7.0, center.y - 6.0),
        ],
        stroke,
    );
}

fn paint_robot_tool(ui: &mut Ui, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.25, color);
    let head = Rect::from_center_size(center, Vec2::new(14.0, 11.0));
    ui.painter()
        .rect_stroke(head, 3.0, stroke, egui::StrokeKind::Outside);
    ui.painter().line_segment(
        [
            egui::pos2(center.x, head.min.y - 3.0),
            egui::pos2(center.x, head.min.y),
        ],
        stroke,
    );
    ui.painter()
        .circle_filled(egui::pos2(center.x, head.min.y - 4.0), 1.4, color);
    ui.painter()
        .circle_filled(egui::pos2(center.x - 3.5, center.y - 1.0), 1.25, color);
    ui.painter()
        .circle_filled(egui::pos2(center.x + 3.5, center.y - 1.0), 1.25, color);
    ui.painter().line_segment(
        [
            egui::pos2(center.x - 3.5, center.y + 3.0),
            egui::pos2(center.x + 3.5, center.y + 3.0),
        ],
        Stroke::new(1.1, color),
    );
}

fn paint_refresh_tool(ui: &mut Ui, center: Pos2, color: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.45, color);
    let r = 6.5;
    let points = [
        egui::pos2(center.x - r, center.y + 0.5),
        egui::pos2(center.x - r + 1.0, center.y - 3.0),
        egui::pos2(center.x - 3.5, center.y - 6.0),
        egui::pos2(center.x + 1.0, center.y - 6.5),
        egui::pos2(center.x + 5.0, center.y - 4.0),
    ];
    for pair in points.windows(2) {
        painter.line_segment([pair[0], pair[1]], stroke);
    }
    painter.line_segment(
        [
            egui::pos2(center.x + 5.0, center.y - 4.0),
            egui::pos2(center.x + 5.0, center.y - 8.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x + 5.0, center.y - 4.0),
            egui::pos2(center.x + 9.0, center.y - 4.0),
        ],
        stroke,
    );
    let points = [
        egui::pos2(center.x + r, center.y - 0.5),
        egui::pos2(center.x + r - 1.0, center.y + 3.0),
        egui::pos2(center.x + 3.5, center.y + 6.0),
        egui::pos2(center.x - 1.0, center.y + 6.5),
        egui::pos2(center.x - 5.0, center.y + 4.0),
    ];
    for pair in points.windows(2) {
        painter.line_segment([pair[0], pair[1]], stroke);
    }
    painter.line_segment(
        [
            egui::pos2(center.x - 5.0, center.y + 4.0),
            egui::pos2(center.x - 5.0, center.y + 8.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x - 5.0, center.y + 4.0),
            egui::pos2(center.x - 9.0, center.y + 4.0),
        ],
        stroke,
    );
}

fn paint_parent_tool(ui: &mut Ui, center: Pos2, color: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.45, color);
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - 8.0),
            egui::pos2(center.x, center.y + 7.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - 8.0),
            egui::pos2(center.x - 6.0, center.y - 2.0),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(center.x, center.y - 8.0),
            egui::pos2(center.x + 6.0, center.y - 2.0),
        ],
        stroke,
    );
}

fn risk_label(level: &str) -> &'static str {
    match level {
        "high" => "高风险",
        "medium" => "中风险",
        "low" => "低风险",
        _ => "风险",
    }
}

fn sidebar_action_row(ui: &mut Ui, title: &str, status: &str, active: bool) -> egui::Response {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let text_color = if response.hovered() {
        TokyoNight::FG_STRONG
    } else {
        TokyoNight::FG
    };
    let status_color = if active {
        if response.hovered() {
            Color32::from_rgb(106, 207, 122)
        } else {
            Color32::from_rgb(78, 176, 96)
        }
    } else if response.hovered() {
        Color32::from_rgb(164, 174, 187)
    } else {
        TokyoNight::COMMENT
    };
    let dot_color = if active {
        TokyoNight::GREEN
    } else {
        Color32::from_rgb(82, 91, 104)
    };
    ui.painter().circle_filled(
        egui::pos2(rect.min.x + 8.0, rect.center().y),
        2.4,
        dot_color,
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 18.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(12.0),
        text_color,
    );
    ui.painter().text(
        egui::pos2(rect.max.x - 8.0, rect.center().y),
        Align2::RIGHT_CENTER,
        status,
        egui::FontId::proportional(10.5),
        status_color,
    );
    response
}
fn main() -> Result<(), eframe::Error> {
    let window_size = [1320.0, 860.0];
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(window_size)
            .with_min_inner_size([1120.0, 720.0])
            .with_position(centered_window_position(window_size))
            .with_decorations(false)
            .with_title("ForgeTerm AI"),
        ..Default::default()
    };

    eframe::run_native(
        "ForgeTerm AI",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

fn centered_window_position(window_size: [f32; 2]) -> [f32; 2] {
    let screen_size = primary_screen_size();
    [
        ((screen_size[0] - window_size[0]) * 0.5).max(0.0),
        ((screen_size[1] - window_size[1]) * 0.5).max(0.0),
    ]
}

#[cfg(windows)]
fn primary_screen_size() -> [f32; 2] {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    let width = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1) as f32;
    let height = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1) as f32;
    [width, height]
}

#[cfg(not(windows))]
fn primary_screen_size() -> [f32; 2] {
    [1920.0, 1080.0]
}
