use tauri::{
    menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder},
    AppHandle,
};
#[tauri::command]
pub fn set_menu_language(app: AppHandle, language: String) -> Result<(), &'static str> {
    let ru = language == "ru";
    let l = |r: &'static str, e: &'static str| if ru { r } else { e };
    let result = (|| -> tauri::Result<()> {
        let settings = MenuItemBuilder::with_id("settings", l("Настройки…", "Settings…"))
            .accelerator("CmdOrCtrl+,")
            .build(&app)?;
        let history = MenuItemBuilder::with_id("history", l("История", "History")).build(&app)?;
        let open = MenuItemBuilder::with_id("open", l("Открыть оригинал…", "Open original…"))
            .accelerator("CmdOrCtrl+O")
            .build(&app)?;
        let save = MenuItemBuilder::with_id("save", l("Сохранить результат…", "Save result…"))
            .accelerator("CmdOrCtrl+S")
            .build(&app)?;
        let undo =
            MenuItemBuilder::with_id("undo", l("Отменить действие", "Undo action")).build(&app)?;
        let redo =
            MenuItemBuilder::with_id("redo", l("Повторить действие", "Redo action")).build(&app)?;
        let application = SubmenuBuilder::new(&app, "Doppel")
            .item(&settings)
            .separator()
            .hide_with_text(l("Скрыть Doppel", "Hide Doppel"))
            .hide_others_with_text(l("Скрыть остальные", "Hide Others"))
            .show_all_with_text(l("Показать все", "Show All"))
            .separator()
            .quit_with_text(l("Завершить Doppel", "Quit Doppel"))
            .build()?;
        let file = SubmenuBuilder::new(&app, l("Файл", "File"))
            .item(&open)
            .item(&save)
            .build()?;
        let edit = SubmenuBuilder::new(&app, l("Правка", "Edit"))
            .item(&undo)
            .item(&redo)
            .separator()
            .cut_with_text(l("Вырезать", "Cut"))
            .copy_with_text(l("Копировать", "Copy"))
            .paste_with_text(l("Вставить", "Paste"))
            .select_all_with_text(l("Выбрать всё", "Select All"))
            .build()?;
        let window = SubmenuBuilder::new(&app, l("Окно", "Window"))
            .item(&history)
            .close_window_with_text(l("Закрыть окно", "Close Window"))
            .build()?;
        let menu = MenuBuilder::new(&app)
            .items(&[&application, &file, &edit, &window])
            .build()?;
        app.set_menu(menu)?;
        Ok(())
    })();
    result.map_err(|_| "MENU_UNAVAILABLE")
}
