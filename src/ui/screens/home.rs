use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Home {
    stub: super::Stub,
}

impl Home {
    pub fn new(_cx: &mut Cx) -> Self {
        Home { stub: super::Stub { title: "Home", tab: Tab::Home } }
    }
}

impl Screen for Home {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}
