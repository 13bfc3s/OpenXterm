use std::collections::HashSet;

use openxterm::controllers::session_tree::{
    folder_rows, hidden_by_collapsed_parent, normalized_folder, FolderRow,
};

fn row(path: &str, depth: usize) -> FolderRow {
    FolderRow {
        path: path.to_string(),
        name: path.rsplit('/').next().unwrap().to_string(),
        depth,
    }
}

#[test]
fn a_subfolder_sits_inside_its_parent() {
    let rows = folder_rows(["Production", "Production/Databases", "Staging"]);
    assert_eq!(
        rows,
        vec![
            row("Production", 0),
            row("Production/Databases", 1),
            row("Staging", 0)
        ]
    );
    assert_eq!(rows[1].name, "Databases");
}

/// A parent with no session of its own still gets a header, or its
/// subfolders would have nothing to sit under.
#[test]
fn an_empty_parent_is_added() {
    assert_eq!(
        folder_rows(["Clients/Acme/Web"]),
        vec![
            row("Clients", 0),
            row("Clients/Acme", 1),
            row("Clients/Acme/Web", 2)
        ]
    );
}

/// As joined text "Prod-old" sorts between "Prod" and "Prod/db"; the tree
/// must keep Prod's subtree together.
#[test]
fn a_subtree_stays_together() {
    let rows = folder_rows(["Prod-old", "Prod/db", "Prod"]);
    let paths: Vec<&str> = rows.iter().map(|row| row.path.as_str()).collect();
    assert_eq!(paths, ["Prod", "Prod/db", "Prod-old"]);
}

#[test]
fn stray_slashes_do_not_make_empty_folders() {
    assert_eq!(folder_rows(["/a//b/"]), vec![row("a", 0), row("a/b", 1)]);
    assert_eq!(normalized_folder("/a//b/"), "a/b");
}

#[test]
fn a_collapsed_parent_hides_everything_inside_it() {
    let collapsed: HashSet<String> = ["Clients".to_string()].into();
    let is_collapsed = |path: &str| collapsed.contains(path);
    assert!(hidden_by_collapsed_parent("Clients/Acme", is_collapsed));
    assert!(hidden_by_collapsed_parent("Clients/Acme/Web", is_collapsed));
    assert!(
        !hidden_by_collapsed_parent("Clients", is_collapsed),
        "its own header stays"
    );
    assert!(!hidden_by_collapsed_parent("Staging", is_collapsed));
}
