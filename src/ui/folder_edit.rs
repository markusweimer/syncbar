use crate::app::{DeviceState, FolderEditState, Message};
use iced::{
    widget::{button, checkbox, column, container, row, rule, scrollable, text, text_input, Space},
    Alignment, Color, Element, Length, Padding,
};

pub fn view<'a>(edit: &'a FolderEditState, devices: &'a [DeviceState]) -> Element<'a, Message> {
    let form = column![
        field("Label", text_input("Display name", &edit.label)
            .on_input(Message::FolderEditLabelChanged)
            .padding(6)
            .into()),
        field("Folder ID", if edit.is_new {
            text_input("auto-generated", &edit.id)
                .on_input(Message::FolderEditIdChanged)
                .padding(6)
                .into()
        } else {
            text_input("", &edit.id)
                .padding(6)
                .into()
        }),
        field("Path", text_input("/path/to/folder", &edit.path)
            .on_input(Message::FolderEditPathChanged)
            .padding(6)
            .into()),
        field("Type", type_buttons(edit).into()),
        devices_section(edit, devices).into(),
        options_section(edit).into(),
    ]
    .spacing(12);

    let footer = {
        let can_save = !edit.id.is_empty() && !edit.path.is_empty();
        let save = {
            let b = button("Save").style(button::primary).padding(Padding::from([6, 16]));
            if can_save { b.on_press(Message::FolderEditSave) } else { b }
        };
        let cancel = button("Cancel")
            .on_press(Message::FolderEditCancel)
            .style(button::secondary)
            .padding(Padding::from([6, 12]));

        let delete_buttons: Element<'_, Message> = if !edit.is_new {
            if edit.confirm_delete {
                row![
                    text("Delete this folder?").size(13).color(Color::from_rgb(0.8, 0.1, 0.1)),
                    button("Delete")
                        .on_press(Message::FolderEditConfirmDelete)
                        .style(button::danger)
                        .padding(Padding::from([6, 12])),
                    button("Cancel")
                        .on_press(Message::FolderEditCancelDelete)
                        .style(button::secondary)
                        .padding(Padding::from([6, 10])),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            } else {
                button("Delete")
                    .on_press(Message::FolderEditDelete)
                    .style(button::danger)
                    .padding(Padding::from([6, 12]))
                    .into()
            }
        } else {
            Space::new().width(Length::Shrink).into()
        };

        let error: Element<'_, Message> = match &edit.error {
            Some(e) => text(e.as_str()).size(12).color(Color::from_rgb(0.8, 0.1, 0.1)).into(),
            None => Space::new().height(0).into(),
        };

        column![
            error,
            row![save, cancel, Space::new().width(Length::Fill), delete_buttons]
                .spacing(8)
                .align_y(Alignment::Center),
        ]
        .spacing(6)
        .padding(Padding::new(12.0))
    };

    let title = if edit.is_new { "Add Folder" } else { "Edit Folder" };

    container(
        column![
            container(text(title).size(16)).padding(Padding::new(12.0)),
            rule::horizontal(1),
            scrollable(container(form).padding(Padding::new(12.0))).height(Length::Fill),
            rule::horizontal(1),
            footer,
        ]
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn field<'a>(label: &'static str, input: Element<'a, Message>) -> Element<'a, Message> {
    column![
        text(label).size(12).color(Color::from_rgb(0.5, 0.5, 0.5)),
        input,
    ]
    .spacing(3)
    .into()
}

fn type_buttons(edit: &FolderEditState) -> impl Into<Element<'_, Message>> {
    let types = [
        ("Send & Receive", "sendreceive"),
        ("Send Only",      "sendonly"),
        ("Receive Only",   "receiveonly"),
    ];
    let buttons = types.iter().map(|(label, value)| {
        let selected = edit.folder_type == *value;
        button(text(*label).size(12))
            .on_press(Message::FolderEditTypeChanged((*value).to_string()))
            .style(if selected { button::primary } else { button::secondary })
            .padding(Padding::from([4, 10]))
            .into()
    });
    row(buttons).spacing(4)
}

fn devices_section<'a>(edit: &'a FolderEditState, devices: &'a [DeviceState]) -> impl Into<Element<'a, Message>> {
    let heading = text("Share with Devices").size(12).color(Color::from_rgb(0.5, 0.5, 0.5));
    let rows: Vec<Element<'_, Message>> = if devices.is_empty() {
        vec![text("No other devices configured").size(13).into()]
    } else {
        devices.iter().map(|d| {
            let name = if d.config.name.is_empty() { "Unknown Device" } else { d.config.name.as_str() };
            let checked = edit.selected_device_ids.contains(&d.config.device_id);
            let id = d.config.device_id.clone();
            checkbox(checked)
                .label(name)
                .on_toggle(move |_| Message::FolderEditDeviceToggled(id.clone()))
                .text_size(13)
                .into()
        }).collect()
    };
    column![heading].extend(rows).spacing(6)
}

fn options_section(edit: &FolderEditState) -> impl Into<Element<'_, Message>> {
    let rescan = row![
        text("Rescan interval (s)").size(13),
        Space::new().width(Length::Fill),
        text_input("3600", &edit.rescan_interval_s)
            .on_input(Message::FolderEditRescanChanged)
            .width(80)
            .padding(4),
    ]
    .align_y(Alignment::Center);

    column![
        text("Options").size(12).color(Color::from_rgb(0.5, 0.5, 0.5)),
        checkbox(edit.paused)
            .label("Pause this folder")
            .on_toggle(|_| Message::FolderEditPausedToggled)
            .text_size(13),
        checkbox(edit.fs_watcher_enabled)
            .label("Watch for changes")
            .on_toggle(|_| Message::FolderEditWatcherToggled)
            .text_size(13),
        rescan,
    ]
    .spacing(6)
}
