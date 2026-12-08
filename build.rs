use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    let files = [
        "qml/Main.qml",
        "qml/HomePage.qml",
        "qml/HeaderBand.qml",
        "qml/NoteRow.qml",
        "qml/NoteList.qml",
        "qml/SectionPage.qml",
        "qml/NotePage.qml",
        "qml/BlockItem.qml",
        "qml/SearchPage.qml",
        "qml/PhotoPage.qml",
        "qml/NewSectionPage.qml",
    ]
    .map(QmlFile::from);
    CxxQtBuilder::new_qml_module(QmlModule::new("Mosaic.Notes").qml_files(files))
        .qt_module("Quick")
        .include_dir("include")
        .file("src/bridge.rs")
        .build();
}
