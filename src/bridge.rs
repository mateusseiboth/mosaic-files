//! Elemento QML `Files`: locais, listagem de pastas, validação de nomes e
//! as operações de arquivo. Copiar, mover, excluir, localizar e medir rodam
//! numa thread e voltam para a thread da tela por `qt_thread().queue`.
//! As regras ficam em `ops`, os textos em `view`; aqui é só a ponte.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("app_id.h");
        fn set_desktop_file_name(name: &QString);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, locations_json)]
        /// "nome", "data", "tamanho" ou "tipo".
        #[qproperty(QString, sort_key)]
        /// Muda a cada operação concluída: as páginas abertas relistam a pasta.
        #[qproperty(i32, revision)]
        #[qproperty(bool, busy)]
        #[qproperty(f64, progress)]
        #[qproperty(QString, progress_text)]
        /// "" ou, escolhendo a pasta de destino, "copiar" / "mover".
        #[qproperty(QString, pick_mode)]
        #[qproperty(QString, search_json)]
        #[qproperty(bool, searching)]
        #[qproperty(QString, properties_json)]
        /// Pasta pedida na linha de comando (o `%U` do .desktop); "" se nenhuma.
        #[qproperty(QString, start_path)]
        #[qproperty(bool, demo)]
        type Files = super::FilesRust;

        #[qinvokable]
        fn refresh_locations(self: Pin<&mut Files>);
        // Itens da pasta, já ordenados, em JSON.
        #[qinvokable]
        fn list(self: &Files, path: &QString) -> QString;
        #[qinvokable]
        fn breadcrumb(self: &Files, path: &QString) -> QString;
        #[qinvokable]
        fn folder_name(self: &Files, path: &QString) -> QString;
        #[qinvokable]
        fn suggest_folder_name(self: &Files, dir: &QString) -> QString;
        // "" se o nome serve; senão a mensagem para mostrar debaixo do campo.
        #[qinvokable]
        fn validate_name(self: &Files, dir: &QString, name: &QString, current: &QString) -> QString;
        #[qinvokable]
        fn create_folder(self: Pin<&mut Files>, dir: &QString, name: &QString) -> bool;
        #[qinvokable]
        fn rename(self: Pin<&mut Files>, path: &QString, name: &QString) -> bool;
        #[qinvokable]
        fn delete_items(self: Pin<&mut Files>, paths_json: &QString);
        // Guarda os itens e entra no modo de escolher o destino.
        #[qinvokable]
        fn start_pick(self: Pin<&mut Files>, mode: &QString, paths_json: &QString);
        #[qinvokable]
        fn cancel_pick(self: Pin<&mut Files>);
        // "mover aqui" / "copiar aqui".
        #[qinvokable]
        fn finish_pick(self: Pin<&mut Files>, dest: &QString);
        #[qinvokable]
        fn open(self: Pin<&mut Files>, path: &QString);
        #[qinvokable]
        fn share(self: Pin<&mut Files>, paths_json: &QString);
        #[qinvokable]
        fn find(self: Pin<&mut Files>, root: &QString, query: &QString);
        #[qinvokable]
        fn load_properties(self: Pin<&mut Files>, path: &QString);

        #[qsignal]
        fn failed(self: Pin<&mut Files>, message: &QString);
    }

    impl cxx_qt::Threading for Files {}
    impl cxx_qt::Initialize for Files {}
}

use core::pin::Pin;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::format::local_offset;
use crate::ops::{self, MAX_RESULTS, OpError, OpProgress, Transfer};
use crate::sort::{SortKey, sort_entries};
use crate::storage::{Location, Storage, build_storage, is_demo};
use crate::uri::parse_start_arg;
use crate::view::{
    EntryView, LocationView, build_entry_view, build_location_view, build_properties_view, describe_folder_name,
    describe_path, to_json,
};

const SORT_DEFAULT: &str = "nome";
const EMPTY_LIST: &str = "[]";
const EMPTY_OBJECT: &str = "{}";

pub struct FilesRust {
    locations_json: QString,
    sort_key: QString,
    revision: i32,
    busy: bool,
    progress: f64,
    progress_text: QString,
    pick_mode: QString,
    search_json: QString,
    searching: bool,
    properties_json: QString,
    start_path: QString,
    demo: bool,
    storage: Arc<dyn Storage>,
    locations: Vec<Location>,
    /// Itens à espera do destino enquanto `pick_mode` não é "".
    picked: Vec<PathBuf>,
    /// Só a resposta da busca mais recente chega à tela.
    search_ticket: u64,
}

impl Default for FilesRust {
    fn default() -> Self {
        Self {
            locations_json: QString::from(EMPTY_LIST),
            sort_key: QString::from(SORT_DEFAULT),
            revision: 0,
            busy: false,
            progress: 0.0,
            progress_text: QString::default(),
            pick_mode: QString::default(),
            search_json: QString::from(EMPTY_LIST),
            searching: false,
            properties_json: QString::from(EMPTY_OBJECT),
            start_path: find_start_path(),
            demo: is_demo(),
            storage: build_storage(),
            locations: Vec::new(),
            picked: Vec::new(),
            search_ticket: 0,
        }
    }
}

impl cxx_qt::Initialize for qobject::Files {
    fn initialize(self: Pin<&mut Self>) {
        self.refresh_locations();
    }
}

fn find_start_path() -> QString {
    let path = std::env::args().skip(1).find_map(|arg| parse_start_arg(&arg));
    QString::from(&path.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())
}

fn to_path(text: &QString) -> PathBuf {
    PathBuf::from(text.to_string())
}

/// A lista de caminhos que a tela manda como JSON (`["/a", "/b"]`).
fn parse_paths(json: &QString) -> Vec<PathBuf> {
    serde_json::from_str::<Vec<String>>(&json.to_string()).unwrap_or_default().into_iter().map(PathBuf::from).collect()
}

/// "Telefone > Documentos" para a pasta onde o item está.
fn describe_parent(locations: &[Location], path: &Path) -> String {
    describe_path(locations, path.parent().unwrap_or(path))
}

impl qobject::Files {
    fn refresh_locations(mut self: Pin<&mut Self>) {
        let locations = self.storage.locations();
        let views: Vec<LocationView> = locations.iter().map(build_location_view).collect();
        self.as_mut().rust_mut().locations = locations;
        self.as_mut().set_locations_json(QString::from(&to_json(&views, EMPTY_LIST)));
    }

    fn list(&self, path: &QString) -> QString {
        let mut entries = self.storage.list(&to_path(path)).unwrap_or_default();
        sort_entries(&mut entries, SortKey::parse(&self.sort_key.to_string()));
        let views: Vec<EntryView> = entries.iter().map(|e| build_entry_view(e, &local_offset, String::new())).collect();
        QString::from(&to_json(&views, EMPTY_LIST))
    }

    fn breadcrumb(&self, path: &QString) -> QString {
        QString::from(&describe_path(&self.locations, &to_path(path)))
    }

    fn folder_name(&self, path: &QString) -> QString {
        QString::from(&describe_folder_name(&self.locations, &to_path(path)))
    }

    fn suggest_folder_name(&self, dir: &QString) -> QString {
        QString::from(&ops::suggest_folder_name(self.storage.as_ref(), &to_path(dir)))
    }

    fn validate_name(&self, dir: &QString, name: &QString, current: &QString) -> QString {
        let current_text = current.to_string();
        let current = (!current_text.is_empty()).then_some(current_text.as_str());
        let checked = ops::check_new_name(self.storage.as_ref(), &to_path(dir), &name.to_string(), current);
        QString::from(checked.err().map(|e| e.message()).unwrap_or_default())
    }

    fn create_folder(self: Pin<&mut Self>, dir: &QString, name: &QString) -> bool {
        let result = ops::create_folder(self.storage.as_ref(), &to_path(dir), &name.to_string()).map(|_| ());
        self.finish_quick(result)
    }

    fn rename(self: Pin<&mut Self>, path: &QString, name: &QString) -> bool {
        let result = ops::rename_item(self.storage.as_ref(), &to_path(path), &name.to_string()).map(|_| ());
        self.finish_quick(result)
    }

    /// Fim de uma operação curta, feita na hora (criar pasta, renomear).
    fn finish_quick(mut self: Pin<&mut Self>, result: Result<(), OpError>) -> bool {
        match result {
            Ok(()) => {
                self.as_mut().bump_revision();
                true
            }
            Err(error) => {
                self.as_mut().failed(&QString::from(&error.message()));
                false
            }
        }
    }

    fn bump_revision(mut self: Pin<&mut Self>) {
        let next = self.revision.wrapping_add(1);
        self.as_mut().set_revision(next);
    }

    fn delete_items(self: Pin<&mut Self>, paths_json: &QString) {
        let sources = parse_paths(paths_json);
        self.run_operation(move |storage, report| ops::delete_items(storage, &sources, report));
    }

    fn start_pick(mut self: Pin<&mut Self>, mode: &QString, paths_json: &QString) {
        if Transfer::parse(&mode.to_string()).is_none() {
            return;
        }
        self.as_mut().rust_mut().picked = parse_paths(paths_json);
        self.as_mut().set_pick_mode(mode.clone());
    }

    fn cancel_pick(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().picked.clear();
        self.as_mut().set_pick_mode(QString::default());
    }

    fn finish_pick(mut self: Pin<&mut Self>, dest: &QString) {
        let Some(transfer) = Transfer::parse(&self.pick_mode.to_string()) else {
            return;
        };
        let sources = std::mem::take(&mut self.as_mut().rust_mut().picked);
        self.as_mut().set_pick_mode(QString::default());
        let dest = to_path(dest);
        self.run_operation(move |storage, report| ops::transfer_items(storage, transfer, &sources, &dest, report));
    }

    /// Roda copiar/mover/excluir numa thread, com a barra de progresso.
    fn run_operation<F>(mut self: Pin<&mut Self>, job: F)
    where
        F: FnOnce(&dyn Storage, &mut dyn FnMut(&OpProgress)) -> Result<(), OpError> + Send + 'static,
    {
        if self.busy {
            return;
        }
        self.as_mut().set_busy(true);
        self.as_mut().set_progress(0.0);
        self.as_mut().set_progress_text(QString::default());
        let storage = Arc::clone(&self.storage);
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            // Só manda para a tela quando o número inteiro da porcentagem ou o
            // item mudam: um arquivo grande geraria milhares de avisos.
            let mut last: Option<(i64, String)> = None;
            let mut report = |p: &OpProgress| {
                let step = ((p.fraction() * 100.0) as i64, p.text.clone());
                if last.as_ref() == Some(&step) {
                    return;
                }
                last = Some(step);
                let (fraction, text) = (p.fraction(), p.text.clone());
                let _ = qt.queue(move |o| o.show_progress(fraction, text));
            };
            let result = job(storage.as_ref(), &mut report);
            let message = result.err().map(|e| e.message());
            let _ = qt.queue(move |o| o.finish_operation(message));
        });
    }

    fn show_progress(mut self: Pin<&mut Self>, fraction: f64, text: String) {
        self.as_mut().set_progress(fraction);
        self.as_mut().set_progress_text(QString::from(&text));
    }

    fn finish_operation(mut self: Pin<&mut Self>, message: Option<String>) {
        self.as_mut().set_busy(false);
        self.as_mut().set_progress(1.0);
        self.as_mut().bump_revision();
        // O espaço livre mudou.
        self.as_mut().refresh_locations();
        if let Some(message) = message {
            self.as_mut().failed(&QString::from(&message));
        }
    }

    fn open(self: Pin<&mut Self>, path: &QString) {
        let path = to_path(path);
        self.spawn_quick(move |storage| storage.open(&path));
    }

    fn share(self: Pin<&mut Self>, paths_json: &QString) {
        let paths = parse_paths(paths_json);
        self.spawn_quick(move |storage| storage.share(&paths));
    }

    /// Abrir e compartilhar chamam programas externos, que podem demorar.
    fn spawn_quick<F>(self: Pin<&mut Self>, job: F)
    where
        F: FnOnce(&dyn Storage) -> Result<(), String> + Send + 'static,
    {
        let storage = Arc::clone(&self.storage);
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let Err(message) = job(storage.as_ref()) else {
                return;
            };
            let _ = qt.queue(move |o| o.failed(&QString::from(&message)));
        });
    }

    fn find(mut self: Pin<&mut Self>, root: &QString, query: &QString) {
        let ticket = self.search_ticket + 1;
        self.as_mut().rust_mut().search_ticket = ticket;
        let (root, query) = (to_path(root), query.to_string());
        if query.trim().is_empty() {
            self.as_mut().set_search_json(QString::from(EMPTY_LIST));
            self.as_mut().set_searching(false);
            return;
        }
        self.as_mut().set_searching(true);
        let storage = Arc::clone(&self.storage);
        let locations = self.locations.clone();
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let found = ops::find_entries(storage.as_ref(), &root, &query, MAX_RESULTS);
            let views: Vec<EntryView> = found
                .iter()
                .map(|e| build_entry_view(e, &local_offset, describe_parent(&locations, &e.path)))
                .collect();
            let json = to_json(&views, EMPTY_LIST);
            let _ = qt.queue(move |o| o.show_search(ticket, json));
        });
    }

    fn show_search(mut self: Pin<&mut Self>, ticket: u64, json: String) {
        // Resposta de uma busca que já foi trocada por outra.
        if ticket != self.search_ticket {
            return;
        }
        self.as_mut().set_search_json(QString::from(&json));
        self.as_mut().set_searching(false);
    }

    fn load_properties(mut self: Pin<&mut Self>, path: &QString) {
        self.as_mut().set_properties_json(QString::from(EMPTY_OBJECT));
        let path = to_path(path);
        let storage = Arc::clone(&self.storage);
        let locations = self.locations.clone();
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let Ok(entry) = storage.stat(&path) else {
                return;
            };
            let measure = ops::measure(storage.as_ref(), &path);
            let view = build_properties_view(&entry, measure, describe_parent(&locations, &path), &local_offset);
            let json = to_json(&view, EMPTY_OBJECT);
            let _ = qt.queue(move |o| o.set_properties_json(QString::from(&json)));
        });
    }
}
