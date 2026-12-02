use crate::app::{Cx, Screen, Tab};
use eframe::egui::Ui;

pub struct Connect {
    stub: super::Stub,
}

impl Connect {
    pub fn new(_cx: &mut Cx) -> Self {
        Connect { stub: super::Stub { title: "Connect", tab: Tab::None } }
    }
}

impl Screen for Connect {
    fn ui(&mut self, ui: &mut Ui, cx: &mut Cx) {
        self.stub.ui(ui, cx)
    }
    fn tab(&self) -> Tab {
        self.stub.tab
    }
}
