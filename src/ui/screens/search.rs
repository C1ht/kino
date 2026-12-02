use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Search {
    stub: super::Stub,
}

impl Search {
    pub fn new(_cx: &mut Cx, _q: String) -> Self {
        Search { stub: super::Stub { title: "Search", tab: Tab::Search } }
    }
}

impl Screen for Search {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}
