//! One module per screen in the design. `make` maps a Route to its screen.

use crate::app::{Cx, Route, Screen, Tab};
use eframe::egui::Ui;

pub mod collections;
pub mod connect;
pub mod home;
pub mod library;
pub mod person;
pub mod search;
pub mod series;
pub mod settings;
pub mod title;
pub mod users;

pub fn make(r: Route, cx: &mut Cx) -> Box<dyn Screen> {
    match r {
        Route::Connect => Box::new(connect::Connect::new(cx)),
        Route::Users => Box::new(users::Users::new(cx)),
        Route::Home => Box::new(home::Home::new(cx)),
        Route::Films => Box::new(library::Library::films(cx)),
        Route::Series => Box::new(library::Library::series(cx)),
        Route::Collection(it) => Box::new(library::Library::collection(cx, it)),
        Route::Collections => Box::new(collections::Collections::new(cx)),
        Route::Title(id) => Box::new(title::Title::new(cx, id)),
        Route::SeriesDetail(id) => Box::new(series::Series::new(cx, id)),
        Route::Person(id) => Box::new(person::Person::new(cx, id)),
        Route::Search(q) => Box::new(search::Search::new(cx, q)),
        Route::Settings => Box::new(settings::Settings::new(cx)),
    }
}

/// Temporary stand-in while a screen is being built.
pub struct Stub {
    pub title: &'static str,
    pub tab: Tab,
}

impl Screen for Stub {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let title = self.title;
        crate::ui::chrome::page(ui, cx, title, self.tab, true, |ui, _cx, pad| {
            ui.horizontal(|ui| {
                ui.add_space(pad);
                crate::ui::chrome::page_title(ui, title, Some("coming soon"));
            });
        });
    }
    fn tab(&self) -> Tab {
        self.tab
    }
}
