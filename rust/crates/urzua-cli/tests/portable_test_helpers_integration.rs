//! The test helpers that stand in for tools whose flags differ between GNU and BSD.

mod common;

use std::process::Command;

fn bsd_sed_dir() -> common::TempDir {
    let dir = common::TempDir::new("urzua-bsd-sed");
    let real = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v sed"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let stub = format!(
        "#!/bin/sh\nif [ \"$1\" = -i ]; then echo \"sed: 1: invalid command code\" >&2; exit 1; fi\nexec {} \"$@\"\n",
        real.trim()
    );
    let path = dir.join("sed");
    std::fs::write(&path, stub).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

#[test]
fn an_in_place_sed_edit_works_where_sed_reads_the_expression_as_a_backup_suffix() {
    let bin = bsd_sed_dir();
    let work = common::TempDir::new("urzua-bsd-sed-work");
    std::fs::write(work.join("f"), "Status: Proposed\n").unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let status = Command::new("sh")
        .args([
            "-c",
            &format!("{}sed -i 's/Proposed/Accepted/' f", common::PORTABLE_SED),
        ])
        .env("PATH", &path)
        .current_dir(&*work)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        std::fs::read_to_string(work.join("f")).unwrap(),
        "Status: Accepted\n"
    );
    assert!(!work.join("f.sedtmp").exists());
}

#[test]
fn a_date_offset_is_computed_without_the_system_date() {
    assert_eq!(common::civil_from_days(0), (1970, 1, 1));
    assert_eq!(common::civil_from_days(19_000), (2022, 1, 8));
    assert_eq!(common::civil_from_days(-1), (1969, 12, 31));
    let today = common::day_offset(0);
    assert_eq!(today.len(), 10, "{today}");
    assert_ne!(common::day_offset(30), today);
    assert_eq!(&common::date_days_ago(3)[..10], common::day_offset(-3));
}
