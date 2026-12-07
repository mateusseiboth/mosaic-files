use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    let files = [
        "qml/Main.qml",
        "qml/HomePage.qml",
        "qml/FolderPage.qml",
        "qml/EntryRow.qml",
        "qml/NameDialog.qml",
        "qml/SortPage.qml",
        "qml/SearchPage.qml",
        "qml/PropertiesPage.qml",
    ]
    .map(QmlFile::from);
    CxxQtBuilder::new_qml_module(QmlModule::new("Mosaic.Files").qml_files(files))
        .qt_module("Quick")
        .include_dir("include")
        .file("src/bridge.rs")
        .build();
}
