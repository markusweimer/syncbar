use crate::app::{DeviceState, FolderState, Message};
use iced::{
    widget::{button, column, container, row, rule, scrollable, text, Space},
    Alignment, Color, Element, Length, Padding,
};

pub fn view<'a>(
    version: Option<&'a str>,
    my_id: Option<&'a str>,
    folders: &'a [FolderState],
    devices: &'a [DeviceState],
    connected: bool,
    gui_url: Option<&'a str>,
) -> Element<'a, Message> {
    let header = {
        let title = text("Syncthing").size(20);
        let ver = text(version.unwrap_or("connecting…")).size(13);

        let mut title_row = row![title].align_y(Alignment::Center).spacing(4);
        title_row = title_row.push(
            button(text("ℹ").size(13).color(Color::from_rgb(0.5, 0.5, 0.5)))
                .on_press(Message::OpenDeviceInfo)
                .style(button::text)
                .padding(Padding::from([0, 2])),
        );
        if gui_url.is_some() {
            title_row = title_row.push(
                button(text("↗").size(13).color(Color::from_rgb(0.4, 0.4, 0.9)))
                    .on_press(Message::OpenWebUi)
                    .style(button::text)
                    .padding(Padding::from([0, 2])),
            );
        }

        let top_row = row![
            title_row,
            Space::new().width(Length::Fill),
            ver,
        ]
        .align_y(Alignment::Center);

        let mut col = column![top_row].spacing(4);

        if let Some(id) = my_id {
            let id_row = row![
                text(id).size(10).color(Color::from_rgb(0.5, 0.5, 0.5)),
                Space::new().width(Length::Fill),
                button(text("⎘").size(11))
                    .on_press(Message::CopyToClipboard(id.to_string()))
                    .style(button::text)
                    .padding(Padding::from([0, 2])),
            ]
            .align_y(Alignment::Center)
            .spacing(4);
            col = col.push(id_row);
        }

        container(col).padding(Padding::new(12.0))
    };

    let folders_section = {
        let heading = row![
            text("Folders").size(16),
            Space::new().width(Length::Fill),
            button(text("+ Add").size(12))
                .on_press(Message::OpenAddFolder)
                .style(button::text)
                .padding(Padding::from([0, 2])),
        ]
        .align_y(Alignment::Center);
        let rows: Vec<Element<'_, Message>> = if folders.is_empty() {
            vec![text("No folders configured").size(13).into()]
        } else {
            folders.iter().map(folder_row).collect()
        };
        column![heading]
            .extend(rows)
            .spacing(4)
            .padding(Padding::new(12.0))
    };

    let devices_section = {
        let heading = text("Devices").size(16);
        let rows: Vec<Element<'_, Message>> = if devices.is_empty() {
            vec![text("No other devices").size(13).into()]
        } else {
            devices.iter().map(device_row).collect()
        };
        column![heading]
            .extend(rows)
            .spacing(4)
            .padding(Padding::new(12.0))
    };

    let actions = row![
        button("Pause All").on_press(Message::PauseAll),
        button("Resume All").on_press(Message::ResumeAll),
        button("Rescan All").on_press(Message::RescanAll),
        button("Restart").on_press(Message::Restart),
    ]
    .spacing(8)
    .padding(Padding::new(12.0));

    let status_dot = if connected { "●" } else { "○" };
    let status_label = if connected { "Connected" } else { "Disconnected" };
    let status_bar = container(
        text(format!("{status_dot} {status_label}")).size(12),
    )
    .padding(Padding::from([4, 12]));

    let body = column![
        header,
        rule::horizontal(1),
        scrollable(
            column![folders_section, rule::horizontal(1), devices_section]
        )
        .height(Length::Fill),
        rule::horizontal(1),
        actions,
        status_bar,
    ]
    .height(Length::Fill);

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn folder_row(f: &FolderState) -> Element<'_, Message> {
    let label = if f.config.label.is_empty() {
        &f.config.id
    } else {
        &f.config.label
    };
    let name = text(label).size(14);
    let path_row = row![
        text(&f.config.path).size(11).color(Color::from_rgb(0.5, 0.5, 0.5)),
        button(text("⎘").size(11))
            .on_press(Message::CopyToClipboard(f.config.path.clone()))
            .style(button::text)
            .padding(Padding::from([0, 2])),
    ]
    .align_y(Alignment::Center)
    .spacing(4);

    let state_str = f.status.as_ref().map(|s| s.state.as_str()).unwrap_or("?");
    let (badge_color, badge_label) = if f.config.paused {
        (Color::from_rgb(0.6, 0.6, 0.6), "Paused")
    } else {
        match state_str {
            "idle" => (Color::from_rgb(0.3, 0.7, 0.3), "Idle"),
            "syncing" => (Color::from_rgb(0.1, 0.6, 0.9), "Syncing"),
            "scanning" => (Color::from_rgb(0.9, 0.7, 0.1), "Scanning"),
            "error" => (Color::from_rgb(0.9, 0.2, 0.2), "Error"),
            other => (Color::from_rgb(0.6, 0.6, 0.6), other),
        }
    };

    let pct = f
        .status
        .as_ref()
        .map(|s| format!("{:.0}%", s.completion_pct()))
        .unwrap_or_default();

    let badge = status_badge(badge_label, badge_color);

    let content = row![
        column![name, path_row].spacing(2),
        Space::new().width(Length::Fill),
        text(pct).size(13),
        badge,
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    let main = button(content)
        .on_press(Message::OpenFolder(f.config.path.clone()))
        .style(button::text)
        .padding(Padding::from([4, 8]))
        .width(Length::Fill);

    let edit = button(text("Edit").size(11).color(Color::from_rgb(0.4, 0.4, 0.9)))
        .on_press(Message::OpenEditFolder(f.config.id.clone()))
        .style(button::text)
        .padding(Padding::from([4, 4]));

    row![main, edit].align_y(Alignment::Center).into()
}

fn device_row(d: &DeviceState) -> Element<'_, Message> {
    let display_name = if d.config.name.is_empty() {
        "Unknown Device"
    } else {
        &d.config.name
    };
    let name = text(display_name).size(14);

    let id = &d.config.device_id;
    let id_row = row![
        text(id).size(10).color(Color::from_rgb(0.5, 0.5, 0.5)),
        button(text("⎘").size(11))
            .on_press(Message::CopyToClipboard(id.clone()))
            .style(button::text)
            .padding(Padding::from([0, 2])),
    ]
    .align_y(Alignment::Center)
    .spacing(4);

    let (color, label) = if d.connected {
        (Color::from_rgb(0.3, 0.7, 0.3), "Connected")
    } else {
        (Color::from_rgb(0.6, 0.6, 0.6), "Disconnected")
    };

    row![
        column![name, id_row].spacing(2),
        Space::new().width(Length::Fill),
        status_badge(label, color),
    ]
    .align_y(Alignment::Center)
    .spacing(8)
    .padding(Padding::from([4, 8]))
    .into()
}

fn status_badge(label: &str, color: Color) -> Element<'_, Message> {
    container(text(label).size(11).color(Color::WHITE))
        .style(move |_theme: &iced::Theme| iced::widget::container::Style {
            background: Some(iced::Background::Color(color)),
            border: iced::Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .padding(Padding::from([2, 6]))
        .into()
}
