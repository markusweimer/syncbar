use crate::app::Message;
use iced::{
    widget::{column, container, row, rule, text, Space},
    Alignment, Color, Element, Length, Padding,
};

pub fn view(
    uptime_secs: u64,
    download_total: u64,
    upload_total: u64,
    local_files: u64,
    local_bytes: u64,
    listeners_active: usize,
    listeners_total: usize,
    discovery_enabled: bool,
    discovery_active: usize,
    discovery_total: usize,
) -> Element<'static, Message> {
    let mut rows: Vec<Element<'static, Message>> = vec![
        info_row("Uptime",     format_duration(uptime_secs)),
        info_row("Downloaded", format_bytes(download_total)),
        info_row("Uploaded",   format_bytes(upload_total)),
        info_row("Local Files", format_count(local_files)),
        info_row("Local Size",  format!("~{}", format_bytes(local_bytes))),
        info_row(
            "Listeners",
            format!("{}/{}", listeners_active, listeners_total),
        ),
    ];

    if discovery_enabled {
        rows.push(info_row(
            "Discovery",
            format!("{}/{}", discovery_active, discovery_total),
        ));
    }

    let body = column(rows).spacing(2);

    container(
        column![
            text("This Device").size(16),
            rule::horizontal(1),
            body,
        ]
        .spacing(8)
        .padding(Padding::new(16.0)),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn info_row(label: &'static str, value: String) -> Element<'static, Message> {
    row![
        text(label).size(13).color(Color::from_rgb(0.5, 0.5, 0.5)),
        Space::new().width(Length::Fill),
        text(value).size(13),
    ]
    .align_y(Alignment::Center)
    .padding(Padding::from([3, 0]))
    .into()
}

fn format_bytes(bytes: u64) -> String {
    const GIB: u64 = 1 << 30;
    const MIB: u64 = 1 << 20;
    const KIB: u64 = 1 << 10;
    if bytes >= GIB {
        format!("{:.1} GiB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{:.1} MiB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes as f64 / KIB as f64)
    } else {
        format!("{} B", bytes)
    }
}

fn format_duration(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{}d {}h", days, hours)
    } else if hours > 0 {
        format!("{}h {}m", hours, mins)
    } else {
        format!("{}m", mins)
    }
}

fn format_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out.chars().rev().collect()
}
