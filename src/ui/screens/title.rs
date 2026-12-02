use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Title {
    stub: super::Stub,
}

impl Title {
    pub fn new(_cx: &mut Cx, _id: String) -> Self {
        Title { stub: super::Stub { title: "Film", tab: Tab::Films } }
    }
}

impl Screen for Title {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}
