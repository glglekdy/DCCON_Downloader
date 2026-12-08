//! 디시콘·아카콘 즐겨찾기(패키지·개별 콘) 저장소.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::models::Site;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct FavoritePackage {
    pub site: Site,
    pub idx: u64,
    pub title: String,
    #[serde(default)]
    pub seller: String,
    #[serde(default)]
    pub thumb_url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct FavoriteItem {
    pub site: Site,
    pub package_idx: u64,
    #[serde(default)]
    pub package_title: String,
    pub sort: u32,
    #[serde(default)]
    pub title: String,
    pub ext: String,
    pub path: String,
    #[serde(default)]
    pub thumb: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Favorites {
    pub packages: Vec<FavoritePackage>,
    pub items: Vec<FavoriteItem>,
}

impl Favorites {
    /// 읽기나 해석에 실패하면 빈 즐겨찾기.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    }

    pub fn has_package(&self, site: Site, idx: u64) -> bool {
        self.packages
            .iter()
            .any(|p| p.site == site && p.idx == idx)
    }

    pub fn has_item(&self, site: Site, package_idx: u64, sort: u32) -> bool {
        self.items
            .iter()
            .any(|i| i.site == site && i.package_idx == package_idx && i.sort == sort)
    }

    /// 이미 있으면 제거하고 false, 없으면 맨 앞에 추가하고 true.
    pub fn toggle_package(&mut self, pkg: FavoritePackage) -> bool {
        if let Some(pos) = self
            .packages
            .iter()
            .position(|p| p.site == pkg.site && p.idx == pkg.idx)
        {
            self.packages.remove(pos);
            false
        } else {
            self.packages.insert(0, pkg);
            true
        }
    }

    /// 이미 있으면 제거하고 false, 없으면 맨 앞에 추가하고 true.
    pub fn toggle_item(&mut self, item: FavoriteItem) -> bool {
        if let Some(pos) = self
            .items
            .iter()
            .position(|i| i.site == item.site && i.package_idx == item.package_idx && i.sort == item.sort)
        {
            self.items.remove(pos);
            false
        } else {
            self.items.insert(0, item);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg(site: Site, idx: u64, title: &str) -> FavoritePackage {
        FavoritePackage {
            site,
            idx,
            title: title.into(),
            seller: "작가".into(),
            thumb_url: "https://dcimg5.dcinside.com/dccon.php?no=1".into(),
        }
    }

    fn item(site: Site, package_idx: u64, sort: u32, title: &str) -> FavoriteItem {
        FavoriteItem {
            site,
            package_idx,
            package_title: "팩".into(),
            sort,
            title: title.into(),
            ext: "gif".into(),
            path: "abc".into(),
            thumb: String::new(),
        }
    }

    #[test]
    fn toggle_package_adds_to_front_and_removes() {
        let mut fav = Favorites::default();
        assert!(fav.toggle_package(pkg(Site::Dccon, 10, "첫번째")));
        assert!(fav.toggle_package(pkg(Site::Dccon, 20, "두번째")));
        assert!(fav.toggle_package(pkg(Site::Arca, 10, "아카")));
        assert_eq!(fav.packages.len(), 3);
        assert_eq!(fav.packages[0].site, Site::Arca);
        assert_eq!(fav.packages[1].idx, 20);
        assert!(fav.has_package(Site::Dccon, 10));
        assert!(fav.has_package(Site::Arca, 10));

        // 같은 idx 여도 site 가 다르면 따로 관리된다.
        assert!(!fav.toggle_package(pkg(Site::Dccon, 10, "첫번째")));
        assert!(!fav.has_package(Site::Dccon, 10));
        assert!(fav.has_package(Site::Arca, 10));
    }

    #[test]
    fn toggle_item_adds_and_removes_by_site_package_sort() {
        let mut fav = Favorites::default();
        assert!(fav.toggle_item(item(Site::Dccon, 100, 1, "웃음")));
        assert!(fav.toggle_item(item(Site::Dccon, 100, 2, "울음")));
        assert!(fav.has_item(Site::Dccon, 100, 1));
        assert!(!fav.has_item(Site::Arca, 100, 1));

        assert!(!fav.toggle_item(item(Site::Dccon, 100, 1, "웃음")));
        assert!(!fav.has_item(Site::Dccon, 100, 1));
        assert_eq!(fav.items.len(), 1);
        assert_eq!(fav.items[0].sort, 2);
    }

    #[test]
    fn roundtrip_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("favorites.json");
        assert_eq!(Favorites::load(&path), Favorites::default());

        let mut fav = Favorites::default();
        fav.toggle_package(pkg(Site::Dccon, 7, "테스트"));
        fav.toggle_item(item(Site::Dccon, 7, 3, "콘"));
        fav.save(&path).unwrap();

        let loaded = Favorites::load(&path);
        assert_eq!(loaded, fav);
    }

    #[test]
    fn corrupt_file_falls_back_to_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("favorites.json");
        std::fs::write(&path, "{broken json").unwrap();
        assert_eq!(Favorites::load(&path), Favorites::default());
    }
}
