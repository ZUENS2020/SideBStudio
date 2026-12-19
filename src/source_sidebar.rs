use super::*;

static REVISION: AtomicU64 = AtomicU64::new(0);

fn link(mount: &str, row: &Value, session: &Session) -> SourceLink {
    let allowed = |op: &str| {
        session.allows(op)
            && row["actions"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == op))
    };
    let icon = match text(&row["icon"]) {
        "star" => "star",
        "heart" => "heart",
        "music" => "music",
        "album" => "album",
        "artist" => "artist",
        "folder" => "folder",
        "time" => "time",
        _ => "list",
    };
    SourceLink {
        mount: mount.into(),
        key: text(&row["key"]).into(),
        title: text(&row["title"]).into(),
        icon: icon.into(),
        section: row["section"] == true,
        create: allowed("create"),
        rename: allowed("rename"),
        delete: allowed("delete"),
        unsubscribe: allowed("subscribe"),
        ..Default::default()
    }
}

/// Iterate each directory independently. Only one page of children is retained.
fn directory(
    s: &Session,
    key: &str,
    revision: u64,
    mut visit: impl FnMut(&Value) -> media::Result<()>,
) -> media::Result<()> {
    let mut seen = std::collections::HashSet::new();
    let mut cursor = Cursor::default();
    while cursor.offset < 1000 {
        if REVISION.load(Ordering::Relaxed) != revision {
            return Err("已取消".into());
        }
        let page = s.list(key, &cursor)?;
        let rows = page["rows"].as_array().ok_or("来源没有返回目录")?;
        let next = cursor.following(&page, rows.len())?;
        let before = seen.len();
        for item in rows {
            if seen.insert(text(&item["key"]).to_owned()) && item["type"] != "track" {
                visit(item)?;
            }
        }
        if seen.len() == before {
            break;
        }
        let Some(next) = next else {
            break;
        };
        cursor = next;
    }
    Ok(())
}

fn index(mount: &str, s: &Session, revision: u64) -> media::Result<Vec<SourceLink>> {
    let mut links = vec![SourceLink {
        mount: mount.into(),
        title: s.name.as_str().into(),
        section: true,
        ..Default::default()
    }];
    // Declared mount points are cheap. Enumerate only the selected root.
    if let Some(vfs) = s.vfs() {
        for root in &vfs.roots {
            links.push(SourceLink {
                mount: mount.into(),
                key: root.key.as_str().into(),
                title: root.title.as_str().into(),
                icon: if root.icon.is_empty() {
                    "folder"
                } else {
                    root.icon.as_str()
                }
                .into(),
                ..Default::default()
            });
        }
        return Ok(links);
    }
    directory(s, "root", revision, |row| {
        let item = link(mount, row, s);
        let expand = item.section;
        links.push(item);
        if expand
            && directory(s, text(&row["key"]), revision, |child| {
                links.push(link(mount, child, s));
                Ok(())
            })
            .is_err()
        {
            if REVISION.load(Ordering::Relaxed) != revision {
                return Err("已取消".into());
            }
            links.push(SourceLink {
                mount: mount.into(),
                title: "重试加载".into(),
                retry: true,
                icon: "repeat".into(),
                ..Default::default()
            });
        }
        Ok(())
    })?;
    Ok(links)
}

pub(super) fn invalidate(u: &Studio, mount: &str) {
    rebuild(u, None, Some(mount))
}
pub(super) fn refresh(u: &Studio, focus: Option<String>) {
    rebuild(u, focus, None)
}
fn rebuild(u: &Studio, focus: Option<String>, dirty: Option<&str>) {
    let revision = REVISION.fetch_add(1, Ordering::Relaxed) + 1;
    let accounts = provider::accounts();
    if accounts.is_empty() {
        u.set_source_links(Default::default());
        return;
    }
    // The current model is the cache. Retain unchanged accounts without
    // re-running their JS workers or fetching their playlists.
    let mut cached = std::collections::HashMap::<String, Vec<SourceLink>>::new();
    for row in u.get_source_links().iter() {
        if Some(row.mount.as_str()) != dirty && Some(row.mount.as_str()) != focus.as_deref() {
            cached.entry(row.mount.to_string()).or_default().push(row);
        }
    }
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let mut links = Vec::new();
        for (mount, name) in accounts {
            if REVISION.load(Ordering::Relaxed) != revision {
                return;
            }
            if let Some(rows) = cached.remove(&mount) {
                links.extend(rows);
                continue;
            }
            let Some(session) = provider::session(&mount) else {
                continue;
            };
            match index(&mount, &session, revision) {
                Ok(rows) => links.extend(rows),
                Err(_) => links.push(SourceLink {
                    mount: mount.into(),
                    title: format!("{name} · 重试").into(),
                    retry: true,
                    icon: "repeat".into(),
                    ..Default::default()
                }),
            }
        }
        let _ = weak.upgrade_in_event_loop(move |u| {
            if REVISION.load(Ordering::Relaxed) != revision {
                return;
            }
            let first = links
                .iter()
                .find(|r| !r.section && !r.retry && Some(r.mount.as_str()) == focus.as_deref())
                .cloned();
            u.set_source_links(ModelRc::new(VecModel::from(links)));
            if let Some(item) = first
                && u.get_page() == 19
                && u.get_source_mount() == item.mount
                && u.get_source_key().is_empty()
            {
                STATE.with_borrow_mut(|b| select(&u, b, item));
            } else if focus.is_some() && u.get_source_key().is_empty() {
                message(&u, "未能读取来源，请在侧栏重试");
            }
        });
    });
}
pub(super) fn select(u: &Studio, b: &mut Browser, item: SourceLink) {
    if item.retry {
        invalidate(u, &item.mount);
        return;
    }
    if item.section && !item.create {
        return;
    }
    reset(u);
    u.set_source_open(false);
    u.set_source_mount(item.mount.clone());
    u.set_source_key(item.key.clone());
    b.mount = item.mount.to_string();
    b.parents.clear();
    b.pending = None;
    b.location = Location {
        key: item.key.to_string(),
        title: item.title.to_string(),
        ..Default::default()
    };
    u.set_page(19);
    APP.with_borrow_mut(|a| {
        a.files.clear_selection();
        sync(u, a)
    });
    if item.section {
        u.set_source_title(item.title);
        b.rows.clear();
        ask(
            u,
            b,
            "create",
            &item.key,
            Value::Null,
            "在当前账号新建歌单".into(),
        )
    } else {
        load(u, b);
    }
}
