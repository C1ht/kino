use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Settings {
    stub: super::Stub,
}

impl Settings {
    pub fn new(_cx: &mut Cx) -> Self {
        Settings { stub: super::Stub { title: "Settings", tab: Tab::None } }
    }
}

impl Screen for Settings {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}
