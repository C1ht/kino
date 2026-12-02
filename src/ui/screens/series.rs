use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Series {
    stub: super::Stub,
}

impl Series {
    pub fn new(_cx: &mut Cx, _id: String) -> Self {
        Series { stub: super::Stub { title: "Series", tab: Tab::Series } }
    }
}

impl Screen for Series {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}
