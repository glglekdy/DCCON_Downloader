import { writable } from 'svelte/store'
import {
  getFavorites,
  imageUrl,
  toggleFavoriteItem,
  toggleFavoritePackage,
  type Brief,
  type FavoriteItem,
  type FavoritePackage,
  type Favorites,
  type Item,
  type Package,
  type Site,
} from '../api'

export const EMPTY_FAVORITES: Favorites = { packages: [], items: [] }

export const favorites = writable<Favorites>(EMPTY_FAVORITES)

/** 개별 콘 즐겨찾기 카드의 선택 키 (패키지 ID + 정렬 번호). */
export function favItemKey(item: Pick<FavoriteItem, 'package_idx' | 'sort'>): number {
  return item.package_idx * 100000 + item.sort
}

export function favoritePackagesFor(favs: Favorites, site: Site): FavoritePackage[] {
  return favs.packages.filter((p) => p.site === site)
}

export function favoriteItemsFor(favs: Favorites, site: Site): FavoriteItem[] {
  return favs.items.filter((i) => i.site === site)
}

export function isPackageFavorited(favs: Favorites, site: Site, idx: number): boolean {
  return favs.packages.some((p) => p.site === site && p.idx === idx)
}

export function isItemFavorited(
  favs: Favorites,
  site: Site,
  packageIdx: number,
  sort: number,
): boolean {
  return favs.items.some((i) => i.site === site && i.package_idx === packageIdx && i.sort === sort)
}

export function favoritePackageFromBrief(site: Site, brief: Brief): FavoritePackage {
  return {
    site,
    idx: brief.idx,
    title: brief.title,
    seller: brief.seller,
    thumb_url: brief.thumb_url,
  }
}

export function favoritePackageFromPackage(site: Site, pkg: Package): FavoritePackage {
  const thumbPath = pkg.list_img_path || pkg.main_img_path
  return {
    site,
    idx: pkg.idx,
    title: pkg.title,
    seller: pkg.seller,
    thumb_url: thumbPath ? imageUrl(thumbPath) : '',
  }
}

export function favoriteItemFromPackage(site: Site, pkg: Package, item: Item): FavoriteItem {
  return {
    site,
    package_idx: pkg.idx,
    package_title: pkg.title,
    sort: item.sort,
    title: item.title,
    ext: item.ext,
    path: item.path,
    thumb: item.thumb,
  }
}

export async function loadFavorites(): Promise<Favorites> {
  const loaded = await getFavorites()
  favorites.set(loaded)
  return loaded
}

// 빠른 연타 시 저장 순서가 뒤섞이지 않도록 직렬화한다.
let pending: Promise<unknown> = Promise.resolve()

function enqueueMutation<T>(fn: () => Promise<T>): Promise<T> {
  const next = pending.then(fn, fn)
  pending = next.catch(() => undefined)
  return next
}

export function togglePkgFavorite(pkg: FavoritePackage): Promise<boolean> {
  return enqueueMutation(async () => {
    const res = await toggleFavoritePackage(pkg)
    favorites.set(res.favorites)
    return res.favorited
  })
}

export function toggleItemFavorite(item: FavoriteItem): Promise<boolean> {
  return enqueueMutation(async () => {
    const res = await toggleFavoriteItem(item)
    favorites.set(res.favorites)
    return res.favorited
  })
}
