use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Person {
    stub: super::Stub,
}

impl Person {
    pub fn new(_cx: &mut Cx, _id: String) -> Self {
        Person { stub: super::Stub { title: "Person", tab: Tab::None } }
    }
}

impl Screen for Person {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}
