use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Library {
    stub: super::Stub,
}

impl Library {
    pub fn new(_cx: &mut Cx) -> Self {
        Library { stub: super::Stub { title: "Films", tab: Tab::Films } }
    }
}

impl Screen for Library {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}

impl Library {
    pub fn films(cx: &mut Cx) -> Self {
        Self::new(cx)
    }
    pub fn series(cx: &mut Cx) -> Self {
        let mut s = Self::new(cx);
        s.stub.title = "Series";
        s.stub.tab = Tab::Series;
        s
    }
    pub fn collection(cx: &mut Cx, _it: crate::jf::Item) -> Self {
        Self::new(cx)
    }
}
