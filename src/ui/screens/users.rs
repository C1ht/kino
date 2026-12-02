use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Users {
    stub: super::Stub,
}

impl Users {
    pub fn new(_cx: &mut Cx) -> Self {
        Users { stub: super::Stub { title: "Who's watching", tab: Tab::None } }
    }
}

impl Screen for Users {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}
