import { get } from 'svelte/store'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Favorites } from '../api'

let backing: Favorites = { packages: [], items: [] }

vi.mock('../api', async (orig) => {
  const real = await orig<typeof import('../api')>()
  return {
    ...real,
    getFavorites: vi.fn(async () => structuredClone(backing)),
    toggleFavoritePackage: vi.fn(async (pkg) => {
      const idx = backing.packages.findIndex((p) => p.site === pkg.site && p.idx === pkg.idx)
      let favorited: boolean
      if (idx >= 0) {
        backing.packages.splice(idx, 1)
        favorited = false
      } else {
        backing.packages.unshift(pkg)
        favorited = true
      }
      return { favorited, favorites: structuredClone(backing) }
    }),
    toggleFavoriteItem: vi.fn(async (item) => {
      const idx = backing.items.findIndex(
        (i) => i.site === item.site && i.package_idx === item.package_idx && i.sort === item.sort,
      )
      let favorited: boolean
      if (idx >= 0) {
        backing.items.splice(idx, 1)
        favorited = false
      } else {
        backing.items.unshift(item)
        favorited = true
      }
      return { favorited, favorites: structuredClone(backing) }
    }),
  }
})

const {
  favorites,
  favItemKey,
  favoriteItemsFor,
  favoritePackagesFor,
  isItemFavorited,
  isPackageFavorited,
  loadFavorites,
  toggleItemFavorite,
  togglePkgFavorite,
} = await import('./favorites')

describe('favorites store', () => {
  beforeEach(() => {
    backing = { packages: [], items: [] }
    favorites.set({ packages: [], items: [] })
  })

  it('패키지 즐겨찾기를 추가·해제하고 사이트별로 구분한다', async () => {
    const added = await togglePkgFavorite({
      site: 'dccon',
      idx: 10,
      title: '만두콘',
      seller: '작가',
      thumb_url: 'https://dcimg5.dcinside.com/dccon.php?no=1',
    })
    expect(added).toBe(true)
    expect(isPackageFavorited(get(favorites), 'dccon', 10)).toBe(true)
    expect(isPackageFavorited(get(favorites), 'arca', 10)).toBe(false)
    expect(favoritePackagesFor(get(favorites), 'dccon')).toHaveLength(1)
    expect(favoritePackagesFor(get(favorites), 'arca')).toHaveLength(0)

    const removed = await togglePkgFavorite({
      site: 'dccon',
      idx: 10,
      title: '만두콘',
      seller: '작가',
      thumb_url: 'https://dcimg5.dcinside.com/dccon.php?no=1',
    })
    expect(removed).toBe(false)
    expect(isPackageFavorited(get(favorites), 'dccon', 10)).toBe(false)
  })

  it('개별 콘 즐겨찾기를 추가·해제하고 고유 키를 만든다', async () => {
    const item = {
      site: 'dccon' as const,
      package_idx: 42,
      package_title: '테스트콘',
      sort: 3,
      title: '웃음',
      ext: 'gif',
      path: 'abc',
      thumb: '',
    }
    expect(await toggleItemFavorite(item)).toBe(true)
    expect(isItemFavorited(get(favorites), 'dccon', 42, 3)).toBe(true)
    expect(favoriteItemsFor(get(favorites), 'dccon')).toHaveLength(1)
    expect(favItemKey(item)).not.toBe(favItemKey({ package_idx: 43, sort: 3 }))

    await loadFavorites()
    expect(isItemFavorited(get(favorites), 'dccon', 42, 3)).toBe(true)

    expect(await toggleItemFavorite(item)).toBe(false)
    expect(isItemFavorited(get(favorites), 'dccon', 42, 3)).toBe(false)
  })
})
