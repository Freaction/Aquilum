use std::collections::{BTreeMap, BTreeSet, HashMap};

use aquilum_health::source::{self, app_root};
use aquilum_health::{tokens, verdict};
use quote::ToTokens;
use syn::visit::Visit;
use syn::{Expr, Lit};

const REGISTRY: &str = "../knowledge base/data-registry.md";
const LASTING: [&str; 13] = ["Mutex", "RwLock", "RefCell", "Cell", "OnceLock", "OnceCell", "LazyLock", "Queue", "AtomicBool", "AtomicUsize", "AtomicU32", "AtomicU64", "AtomicI64"];
const GROWING: [&str; 7] = ["HashMap", "BTreeMap", "HashSet", "BTreeSet", "VecDeque", "Recent", "Cache"];
const SHARED: [&str; 2] = ["Mutex", "RwLock"];
const WHOLE: [&str; 2] = ["App", "Core"];
const HOMES: [&str; 5] = ["data_dir", "app_data", "app_data_dir", "temp_dir", "AQUILUM_FOLDER"];
const THREADS: [&str; 5] = ["spawn", "background", "detach", "deliver", "Queue"];
const MOMENTS: [(&str, &str); 3] = [("Hide", "сворачивание"), ("Tab", "вкладка"), ("Vault", "смена базы")];

#[derive(Default)]
struct Kept {
    path: String,
    texts: HashMap<String, String>,
    found: BTreeSet<String>,
    moments: BTreeMap<String, String>,
}

fn has(tokens: impl ToTokens, words: &[&str]) -> bool {
    let mut found = false;
    tokens::words(tokens.to_token_stream(), |word| found |= words.contains(&word.as_str()));
    found
}

fn text(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(lit) => match &lit.lit {
            Lit::Str(text) => Some(text.value()),
            _ => None,
        },
        Expr::Reference(inner) => text(&inner.expr),
        _ => None,
    }
}

impl Kept {
    fn named(&self, expr: &Expr) -> Option<String> {
        let name = expr.to_token_stream().to_string();
        text(expr).or_else(|| self.texts.get(name.rsplit(' ').next()?).cloned())
    }

    fn last(expr: &Expr) -> String {
        let mut last = String::new();
        tokens::words(expr.to_token_stream(), |word| last = word);
        last
    }
}

impl<'ast> Visit<'ast> for Kept {
    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        if has(&item.ty, &LASTING) {
            self.found.insert(format!("{}::{}", self.path, item.ident));
        }
        syn::visit::visit_item_static(self, item);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if mac.path.segments.last().is_some_and(|segment| segment.ident == "thread_local") {
            let mut flat = Vec::new();
            tokens::flat(mac.tokens.clone(), &mut flat);
            let words: Vec<&str> = flat.iter().map(|(word, _)| word.as_str()).collect();
            for at in 0..words.len().saturating_sub(1) {
                if words[at] == "static" && !words[..at].ends_with(&["#", "[", "cfg", "(", "test", ")", "]"]) {
                    self.found.insert(format!("{}::{}", self.path, words[at + 1]));
                }
            }
        }
    }

    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        let whole = WHOLE.iter().any(|name| item.ident == name);
        for field in &item.fields {
            if let Some(name) = &field.ident
                && !source::is_test(&field.attrs)
                && !matches!(field.ty, syn::Type::Reference(_))
                && (whole || has(&field.ty, &GROWING) || has(&field.ty, &SHARED) && has(&field.ty, &["Vec"]))
            {
                let owner = if whole { item.ident.to_string() } else { format!("{}::{}", self.path, item.ident) };
                self.found.insert(format!("{owner}::{name}"));
            }
        }
    }

    fn visit_impl_item_const(&mut self, item: &'ast syn::ImplItemConst) {
        if item.ident == "FOLDER"
            && let Some(name) = self.named(&item.expr)
        {
            self.found.insert(format!("файл {name}"));
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        if call.method == "join"
            && let Some(arg) = call.args.first()
            && HOMES.contains(&Self::last(&call.receiver).as_str())
            && let Some(name) = self.named(arg)
        {
            self.found.insert(format!("файл {name}"));
        }
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        let called = call.func.to_token_stream().to_string();
        let known = called.split(" :: ").any(|part| THREADS.contains(&part));
        if known && let Some(name) = call.args.first().and_then(text) {
            self.found.insert(format!("поток {name}"));
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_expr_struct(&mut self, item: &'ast syn::ExprStruct) {
        let field = |name: &str| item.fields.iter().find(|field| field.member.to_token_stream().to_string() == name).map(|field| &field.expr);
        if item.path.is_ident("Cache")
            && let (Some(name), Some(when)) = (field("name").and_then(text), field("when"))
        {
            let moments: Vec<&str> = MOMENTS.iter().filter(|(moment, _)| has(when, &[moment])).map(|(_, title)| *title).collect();
            self.moments.insert(name, moments.join(", "));
        }
        syn::visit::visit_expr_struct(self, item);
    }
}

struct Texts(HashMap<String, String>);

impl<'ast> Visit<'ast> for Texts {
    fn visit_item_const(&mut self, item: &'ast syn::ItemConst) {
        if let Some(value) = text(&item.expr) {
            self.0.insert(item.ident.to_string(), value);
        }
    }
}

fn kept() -> Kept {
    let sources = source::load();
    let mut texts = Texts(HashMap::new());
    source::production(&sources).for_each(|source| texts.visit_file(&source.file));
    let mut kept = Kept { texts: texts.0, ..Kept::default() };
    for source in source::production(&sources).filter(|source| !source.path.starts_with("health/")) {
        kept.path = source.path.clone();
        kept.visit_file(&source.file);
    }
    kept
}

fn cells(line: &str) -> Vec<String> {
    line.trim().trim_matches('|').split('|').map(|cell| cell.trim().to_owned()).collect()
}

fn names(cell: &str) -> impl Iterator<Item = &str> {
    cell.split('`').skip(1).step_by(2)
}

#[test]
fn everything_the_app_keeps_has_a_cleanup_in_the_registry() {
    let Ok(registry) = std::fs::read_to_string(app_root().join(REGISTRY)) else { return };
    let rows: Vec<Vec<String>> = registry.lines().filter(|line| line.starts_with('|') && !line.contains("---")).map(cells).collect();
    let kept = kept();
    let mut findings = Vec::new();
    let mut written = BTreeSet::new();
    for row in &rows {
        if row.iter().any(String::is_empty) {
            findings.push(format!("в строке пустая ячейка: {}", row.join(" | ")));
        }
        for name in names(&row[0]) {
            if !written.insert(name.to_owned()) {
                findings.push(format!("записано дважды: {name}"));
            }
        }
    }
    findings.extend(kept.found.difference(&written).map(|name| format!("нет в реестре, впишите, что это и когда очищается: {name}")));
    findings.extend(written.difference(&kept.found).filter(|name| !kept.moments.contains_key(*name)).map(|name| format!("в коде этого больше нет: {name}")));
    for (name, moments) in &kept.moments {
        if !rows.iter().any(|row| names(&row[0]).any(|written| written == name) && row.get(1) == Some(moments)) {
            findings.push(format!("каталог очистки: {name} очищается в моменты {moments}"));
        }
    }
    verdict("реестр данных и кэшей", findings);
}
