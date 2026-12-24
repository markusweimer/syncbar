// muda::Menu::ns_menu() returns *mut c_void because muda has no dependency on
// objc2-app-kit. We must cast to &NSMenu to call NSStatusItem::setMenu.
//
// Safety: muda retains the NSMenu for the lifetime of its Menu value, which we
// store in TRAY_MENU for the process lifetime. NSStatusItem::setMenu retains it
// independently after this call, so the reference is always valid.
#![allow(unsafe_code)]

pub(super) fn as_ns_menu(menu: &muda::Menu) -> &objc2_app_kit::NSMenu {
    use muda::ContextMenu;
    unsafe { &*(menu.ns_menu() as *const objc2_app_kit::NSMenu) }
}
