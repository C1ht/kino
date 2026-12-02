use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Collections {
    stub: super::Stub,
}

impl Collections {
    pub fn new(_cx: &mut Cx) -> Self {
        Collections { stub: super::Stub { title: "Collections", tab: Tab::Films } }
    }
}

impl Screen for Collections {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}
