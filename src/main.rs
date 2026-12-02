// 隐藏 Windows 上程序启动时附带的黑色控制台窗口（GUI 程序用 Windows 子系统）
#![windows_subsystem = "windows"]

use std::{
    fs, io,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use eframe::egui;

fn main() -> eframe::Result<()> {
    let image = image::load_from_memory(include_bytes!("../assets/countdown.png"))
        .expect("assets/countdown.png should be a valid PNG")
        .to_rgba8();
    let (width, height) = image.dimensions();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([460.0, 380.0])
            .with_resizable(false)
            .with_icon(egui::IconData {
                rgba: image.into_raw(),
                width,
                height,
            }),
        ..Default::default()
    };

    eframe::run_native(
        "倒计时/正计时",
        options,
        Box::new(|creation_context| {
            configure_chinese_fonts(&creation_context.egui_ctx)?;
            Ok(Box::new(CountdownApp::default()))
        }),
    )
}

fn configure_chinese_fonts(context: &egui::Context) -> Result<(), io::Error> {
    let windows_dir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "WINDIR environment variable is missing",
            )
        })?;
    let fonts_dir = windows_dir.join("Fonts");
    let font_path = ["simhei.ttf", "msyh.ttf", "simsun.ttf"]
        .iter()
        .map(|name| fonts_dir.join(name))
        .find(|path| path.is_file())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No supported Chinese font was found"))?;

    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "chinese".to_owned(),
        Arc::new(egui::FontData::from_owned(fs::read(font_path)?)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, "chinese".to_owned());
    }
    context.set_fonts(fonts);
    Ok(())
}

struct CountdownApp {
    hours: String,
    minutes: String,
    seconds: String,
    deadline: Option<Instant>,
    countdown_duration: Duration,
    completed: bool,
    error: Option<String>,
    completion_started: Option<Instant>,
}

impl Default for CountdownApp {
    fn default() -> Self {
        Self {
            hours: "0".to_owned(),
            minutes: "0".to_owned(),
            seconds: "0".to_owned(),
            deadline: None,
            countdown_duration: Duration::ZERO,
            completed: false,
            error: None,
            completion_started: None,
        }
    }
}

impl CountdownApp {
    fn start(&mut self) {
        let parsed = (|| {
            let hours = parse_time(&self.hours, "小时")?;
            let minutes = parse_time(&self.minutes, "分钟")?;
            let seconds = parse_time(&self.seconds, "秒")?;

            // 不限制分钟/秒必须小于 60，任何非负数都由下方统一换算成总秒数
            // （例如 121 秒会自动显示为 00:02:01）

            let total_seconds = hours
                .checked_mul(3600)
                .and_then(|hours| {
                    minutes
                        .checked_mul(60)
                        .and_then(|minutes| hours.checked_add(minutes))
                })
                .and_then(|total| total.checked_add(seconds))
                .ok_or_else(|| "倒计时时间太长".to_owned())?;

            Ok(total_seconds)
        })();

        match parsed {
            Ok(total_seconds) => {
                let duration = Duration::from_secs(total_seconds);
                if duration.is_zero() {
                    self.deadline = None;
                    self.countdown_duration = Duration::ZERO;
                    self.completed = true;
                    self.completion_started = Some(Instant::now());
                    self.error = None;
                } else {
                    match Instant::now().checked_add(duration) {
                        Some(deadline) => {
                            self.deadline = Some(deadline);
                            self.countdown_duration = duration;
                            self.completed = false;
                            self.completion_started = None;
                            self.error = None;
                        }
                        None => self.error = Some("倒计时时间太长".to_owned()),
                    }
                }
            }
            Err(message) => self.error = Some(message),
        }
    }
}

fn parse_time(value: &str, name: &str) -> Result<u64, String> {
    let value = value.trim();
    // 空值按 0 处理，方便只填其中一个输入框
    if value.is_empty() {
        return Ok(0);
    }
    // 负数明确拒绝（u64 本身也无法解析负数，这里给出更清晰的提示）
    if value.starts_with('-') {
        return Err(format!("{name}不能为负数"));
    }
    value
        .parse::<u64>()
        .map_err(|_| format!("请输入有效的{name}"))
}

fn paint_timer_ring(
    ui: &mut egui::Ui,
    total_seconds: u64,
    progress: f32,
    label: &str,
    label_color: egui::Color32,
) {
    let size = egui::vec2(194.0, 194.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = 84.0;
    let stroke_width = 8.0_f32;
    let segments = 128;
    let ring_point = |step: f32| {
        let angle = -std::f32::consts::FRAC_PI_2
            + std::f32::consts::TAU * step / segments as f32;
        center + egui::vec2(angle.cos(), angle.sin()) * radius
    };

    let background_points = (0..=segments)
        .map(|step| ring_point(step as f32))
        .collect();
    painter.add(egui::Shape::line(
        background_points,
        egui::Stroke::new(stroke_width, egui::Color32::from_gray(210)),
    ));

    let progress = progress.clamp(0.0, 1.0);
    if progress > 0.0 {
        let end_step = progress * segments as f32;
        let last_full_step = end_step.floor() as usize;
        let mut points: Vec<_> = (0..=last_full_step)
            .map(|step| ring_point(step as f32))
            .collect();
        if last_full_step < segments {
            points.push(ring_point(end_step));
        }
        painter.add(egui::Shape::line(
            points,
            egui::Stroke::new(stroke_width, egui::Color32::from_rgb(150, 210, 245)),
        ));
    }

    painter.text(
        center + egui::vec2(0.0, -14.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(16.0),
        label_color,
    );
    painter.text(
        center + egui::vec2(0.0, 16.0),
        egui::Align2::CENTER_CENTER,
        format!(
            "{:02}:{:02}:{:02}",
            total_seconds / 3600,
            (total_seconds / 60) % 60,
            total_seconds % 60
        ),
        egui::FontId::proportional(26.0),
        ui.visuals().text_color(),
    );
}

impl eframe::App for CountdownApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        let remaining = self
            .deadline
            .map(|deadline| deadline.saturating_duration_since(Instant::now()));

        if remaining.is_some_and(|duration| duration.is_zero()) {
            self.deadline = None;
            self.completed = true;
            self.completion_started = Some(Instant::now());
        } else if self.deadline.is_some() {
            context.request_repaint_after(Duration::from_millis(100));
        }

        egui::CentralPanel::default().show(context, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                let direct_countup = self.completed && self.countdown_duration.is_zero();
                ui.heading(if direct_countup { "正计时" } else { "倒计时" });
                ui.add_space(8.0);
                ui.label("设置时间，让每一秒都清晰可见");
                ui.add_space(28.0);

                if let Some(remaining) = remaining.filter(|_| self.deadline.is_some()) {
                    let total_seconds = remaining
                        .as_secs()
                        .saturating_add(u64::from(remaining.subsec_nanos() > 0));
                    let progress =
                        1.0 - remaining.as_secs_f32() / self.countdown_duration.as_secs_f32();
                    paint_timer_ring(
                        ui,
                        total_seconds,
                        progress,
                        "剩余时间",
                        ui.visuals().text_color(),
                    );
                    ui.add_space(8.0);

                    if ui.button("取消").clicked() {
                        self.deadline = None;
                        self.countdown_duration = Duration::ZERO;
                    }
                } else if self.completed {
                    let elapsed = self
                        .completion_started
                        .map_or(Duration::ZERO, |started| started.elapsed());
                    let label = if direct_countup {
                        "正计时"
                    } else {
                        "计时结束"
                    };
                    let label_color = if direct_countup {
                        ui.visuals().text_color()
                    } else if elapsed.as_millis().div_ceil(500) % 2 == 0 {
                        egui::Color32::from_rgb(220, 40, 40)
                    } else {
                        egui::Color32::from_rgb(245, 180, 180)
                    };
                    paint_timer_ring(ui, elapsed.as_secs(), 1.0, label, label_color);
                    ui.add_space(8.0);

                    if ui.button("重新开始").clicked() {
                        self.completed = false;
                        self.completion_started = None;
                    }
                } else {
                    // 「[输入框] 时 [输入框] 分 [输入框] 秒」并排同一行，整体水平居中。
                    // 每个 group 用固定宽高的容器 + cross_align=Center，
                    // 让 label 与输入框在同一水平中线对齐；再用精确左留白居中整行。
                    // （已用 egui 布局探针实测：中线差 0，整行中心 = 窗口中心）
                    let field_width = 56.0;   // 输入框宽度（缩小）
                    let field_height = 36.0;  // 输入框高度
                    let group_height = 44.0;  // 每组容器高度
                    let label_gap = 6.0;      // 标签与输入框间距
                    let group_gap = 16.0;     // 相邻两组间距
                    let label_width = 13.0;   // 中文标签实测宽度
                    let group_width = label_width + label_gap + field_width;
                    let row_width = group_width * 3.0 + group_gap * 2.0;
                    let saved_item_spacing = ui.spacing().item_spacing;
                    let left_pad = ((ui.available_width() - row_width) / 2.0).max(0.0);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(left_pad);

                        let fields: [(&str, &mut String); 3] = [
                            ("时", &mut self.hours),
                            ("分", &mut self.minutes),
                            ("秒", &mut self.seconds),
                        ];
                        for (i, (label, value)) in fields.into_iter().enumerate() {
                            ui.allocate_ui_with_layout(
                                egui::vec2(group_width, group_height),
                                egui::Layout::left_to_right(egui::Align::Center)
                                    .with_cross_align(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.add_sized(
                                        [field_width, field_height],
                                        egui::TextEdit::singleline(value)
                                            .horizontal_align(egui::Align::Center)
                                            .vertical_align(egui::Align::Center),
                                    );
                                    ui.add_space(label_gap);
                                    ui.label(label);
                                },
                            );
                            if i < 2 {
                                ui.add_space(group_gap);
                            }
                        }

                        ui.spacing_mut().item_spacing = saved_item_spacing;
                    });
                    ui.add_space(20.0);

                    if ui
                        .add_sized([260.0, 44.0], egui::Button::new("开始"))
                        .clicked()
                        || context.input(|input| input.key_pressed(egui::Key::Enter))
                    {
                        self.start();
                    }

                    if let Some(error) = &self.error {
                        ui.add_space(12.0);
                        ui.colored_label(egui::Color32::LIGHT_RED, error);
                    }
                }
            });
        });

        if self.completed {
            context.request_repaint_after(Duration::from_millis(100));
        }
    }
}
