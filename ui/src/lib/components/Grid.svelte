<script lang="ts">
  import { onDestroy } from 'svelte'
  import {
    copyItem,
    imageUrl,
    isCmdError,
    type Brief,
    type FavoriteItem,
    type Item,
    type Package,
    type Site,
  } from '../api'
  import {
    favoriteItemFromPackage,
    favoritePackageFromBrief,
    favorites,
    favItemKey,
    isItemFavorited,
    isPackageFavorited,
    toggleItemFavorite,
    togglePkgFavorite,
  } from '../stores/favorites'
  import { showNotice } from '../stores/notice'
  import { settings } from '../stores/settings'
  import { selection, showView, viewState } from '../stores/view'
  import Card from './Card.svelte'
  import Thumb from './Thumb.svelte'

  // 1.3.0 과 같은 캐시 파일을 쓰도록 확장자를 고정한다 (main_window.py: 목록 썸네일 png, 움짤 포스터 jpg).
  // 실제 형식이 달라도 WebView 가 이미지 내용을 보고 디코딩한다.
  const LIST_THUMB_EXT = 'png'
  const POSTER_EXT = 'jpg'

  const animate = $derived($settings?.animate_gifs ?? true)
  const sel = $derived($selection)
  const favs = $derived($favorites)

  let copiedKey = $state<number | null>(null)
  let copyTimer: ReturnType<typeof setTimeout> | undefined
  let copySeq = 0

  onDestroy(() => clearTimeout(copyTimer))

  function openPkg(site: Site, id: number) {
    void showView({ kind: 'package', site, id })
  }

  async function copySticker(
    e: MouseEvent,
    site: Site,
    path: string,
    ext: string,
    label: string,
    key: number,
  ) {
    e.preventDefault()
    const mine = ++copySeq
    try {
      const res = await copyItem(site, imageUrl(path), ext, label)
      if (mine !== copySeq) return
      copiedKey = key
      clearTimeout(copyTimer)
      copyTimer = setTimeout(() => {
        if (copiedKey === key) copiedKey = null
      }, 950)
      const suffix = res.kind === 'file' ? '움짤 파일을 클립보드에 복사했습니다.' : '클립보드에 복사했습니다.'
      showNotice(`“${label}” ${suffix}`, 2200)
    } catch (err) {
      if (mine !== copySeq) return
      showNotice(isCmdError(err) ? err.message : String(err))
    }
  }

  async function toggleBriefFav(site: Site, brief: Brief) {
    try {
      const added = await togglePkgFavorite(favoritePackageFromBrief(site, brief))
      showNotice(added ? `“${brief.title}” 즐겨찾기에 추가했습니다.` : `“${brief.title}” 즐겨찾기에서 제거했습니다.`, 2000)
    } catch (err) {
      showNotice(isCmdError(err) ? err.message : String(err))
    }
  }

  async function togglePkgItemFav(site: Site, pkg: Package, item: Item) {
    const label = item.title || `#${item.sort}`
    try {
      const added = await toggleItemFavorite(favoriteItemFromPackage(site, pkg, item))
      showNotice(added ? `“${label}” 즐겨찾기에 추가했습니다.` : `“${label}” 즐겨찾기에서 제거했습니다.`, 2000)
    } catch (err) {
      showNotice(isCmdError(err) ? err.message : String(err))
    }
  }

  async function toggleFavItem(item: FavoriteItem) {
    const label = item.title || `#${item.sort}`
    try {
      const added = await toggleItemFavorite(item)
      showNotice(added ? `“${label}” 즐겨찾기에 추가했습니다.` : `“${label}” 즐겨찾기에서 제거했습니다.`, 2000)
    } catch (err) {
      showNotice(isCmdError(err) ? err.message : String(err))
    }
  }
</script>

{#key $viewState.gen}
{#if $viewState.pkg}
  {@const pkg = $viewState.pkg}
  <div class="grid">
    {#each pkg.items as item (item.sort)}
      {@const label = item.title || `#${item.sort}`}
      <Card
        title={label}
        subtitle={item.ext.toUpperCase()}
        selected={sel.has(item.sort)}
        favorited={isItemFavorited(favs, $viewState.site, pkg.idx, item.sort)}
        copied={copiedKey === item.sort}
        tooltip={`${label}\n클릭: 선택\n우클릭: 클립보드에 복사`}
        onToggle={() => selection.toggle(item.sort)}
        onFavorite={() => void togglePkgItemFav($viewState.site, pkg, item)}
        onContextMenu={(e) => void copySticker(e, $viewState.site, item.path, item.ext, label, item.sort)}
      >
        <Thumb
          src={imageUrl(item.path)}
          ext={item.ext}
          poster={item.thumb ? { src: item.thumb, ext: POSTER_EXT } : null}
          gen={$viewState.gen}
          site={$viewState.site}
          {animate}
        />
      </Card>
    {/each}
  </div>
{:else if $viewState.favItems.length}
  <div class="grid">
    {#each $viewState.favItems as item (favItemKey(item))}
      {@const key = favItemKey(item)}
      {@const label = item.title || `#${item.sort}`}
      <Card
        title={label}
        subtitle={item.package_title || item.ext.toUpperCase()}
        selected={sel.has(key)}
        favorited={true}
        copied={copiedKey === key}
        tooltip={`${label}\n우클릭: 클립보드에 복사\n더블클릭: 패키지 열기\n클릭: 선택`}
        onToggle={() => selection.toggle(key)}
        onOpen={() => openPkg(item.site, item.package_idx)}
        onFavorite={() => void toggleFavItem(item)}
        onContextMenu={(e) => void copySticker(e, item.site, item.path, item.ext, label, key)}
      >
        <Thumb
          src={imageUrl(item.path)}
          ext={item.ext}
          poster={item.thumb ? { src: item.thumb, ext: POSTER_EXT } : null}
          gen={$viewState.gen}
          site={item.site}
          {animate}
        />
      </Card>
    {/each}
  </div>
{:else if $viewState.rows.length}
  <div class="grid">
    {#each $viewState.rows as brief (brief.idx)}
      <Card
        title={brief.title}
        subtitle={brief.seller}
        selected={sel.has(brief.idx)}
        favorited={isPackageFavorited(favs, $viewState.site, brief.idx)}
        tooltip={`${brief.title}\n클릭: 선택 (패키지 전체 받기)\n더블클릭: 안을 열어보기`}
        checkTooltip="선택하면 패키지 전체를 받습니다"
        onToggle={() => selection.toggle(brief.idx)}
        onOpen={() => openPkg($viewState.site, brief.idx)}
        onFavorite={() => void toggleBriefFav($viewState.site, brief)}
      >
        <Thumb
          src={brief.thumb_url}
          ext={LIST_THUMB_EXT}
          gen={$viewState.gen}
          site={$viewState.site}
          animate={false}
        />
      </Card>
    {/each}
  </div>
{/if}
{/key}

<style>
  .grid {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 4px 22px 24px;
  }
</style>
