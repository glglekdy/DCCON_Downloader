<script lang="ts">
  import { isCmdError } from '../api'
  import {
    favoriteItemsFor,
    favoritePackageFromPackage,
    favoritePackagesFor,
    favorites,
    isPackageFavorited,
    togglePkgFavorite,
  } from '../stores/favorites'
  import { loading } from '../stores/nav'
  import { showNotice } from '../stores/notice'
  import { goPage, showView, stepPage, viewState, type FavoritesTab } from '../stores/view'
  import PageJump from './PageJump.svelte'

  let jumping = $state(false)
  const s = $derived($viewState)
  const favs = $derived($favorites)
  const pkgFav = $derived(s.pkg ? isPackageFavorited(favs, s.site, s.pkg.idx) : false)
  const favPkgCount = $derived(favoritePackagesFor(favs, s.site).length)
  const favItemCount = $derived(favoriteItemsFor(favs, s.site).length)

  async function toggleCurrentPkgFav() {
    if (!s.pkg) return
    const pkg = s.pkg
    try {
      const added = await togglePkgFavorite(favoritePackageFromPackage(s.site, pkg))
      showNotice(
        added ? `“${pkg.title}” 즐겨찾기에 추가했습니다.` : `“${pkg.title}” 즐겨찾기에서 제거했습니다.`,
        2000,
      )
    } catch (err) {
      showNotice(isCmdError(err) ? err.message : String(err))
    }
  }

  function switchFavSub(sub: FavoritesTab) {
    if (s.view?.kind !== 'favorites' || s.view.sub === sub) return
    void showView({ kind: 'favorites', site: s.site, sub })
  }
</script>

<header class="heading">
  <div class="row">
    <h1 class="crumb">{s.crumb}</h1>
    {#if s.resultText}
      <span class="result">{s.resultText}</span>
    {/if}
    <span class="spacer"></span>
    {#if s.pkg}
      <button
        type="button"
        class="fav-btn"
        class:on={pkgFav}
        aria-pressed={pkgFav}
        title={pkgFav ? '이 패키지 즐겨찾기 해제' : '이 패키지 즐겨찾기 추가'}
        onclick={() => void toggleCurrentPkgFav()}
      >
        <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true">
          <path
            d="M8 1.4l2.06 4.17 4.6.67-3.33 3.25.79 4.58L8 11.9l-4.12 2.17.79-4.58L1.34 6.24l4.6-.67L8 1.4z"
            fill={pkgFav ? 'currentColor' : 'none'}
            stroke="currentColor"
            stroke-width="1.4"
            stroke-linejoin="round"
          />
        </svg>
        <span>{pkgFav ? '즐겨찾기됨' : '즐겨찾기'}</span>
      </button>
    {:else if s.view?.kind === 'favorites'}
      <div class="fav-segment" role="tablist" aria-label="즐겨찾기 종류">
        <button
          type="button"
          role="tab"
          class="fav-seg"
          class:checked={s.view.sub === 'packages'}
          aria-selected={s.view.sub === 'packages'}
          onclick={() => switchFavSub('packages')}
        >
          패키지 <span class="cnt">{favPkgCount}</span>
        </button>
        <button
          type="button"
          role="tab"
          class="fav-seg"
          class:checked={s.view.sub === 'items'}
          aria-selected={s.view.sub === 'items'}
          onclick={() => switchFavSub('items')}
        >
          개별 콘 <span class="cnt">{favItemCount}</span>
        </button>
      </div>
    {:else if s.paged}
      <button
        type="button"
        class="ghost step"
        title="이전 페이지"
        aria-label="이전 페이지"
        disabled={$loading || s.page <= 1}
        onclick={() => stepPage(-1)}>‹</button
      >
      <button
        type="button"
        class="ghost"
        title="눌러서 원하는 페이지로 이동"
        disabled={$loading}
        onclick={() => s.pages > 1 && (jumping = true)}>{s.page} / {s.pages}</button
      >
      <button
        type="button"
        class="ghost step"
        title="다음 페이지"
        aria-label="다음 페이지"
        disabled={$loading || s.page >= s.pages}
        onclick={() => stepPage(1)}>›</button
      >
    {/if}
  </div>
  {#if s.hint}
    <div class="hint">{s.hint}</div>
  {/if}
</header>

{#if jumping}
  <PageJump page={s.page} pages={s.pages} onJump={goPage} onClose={() => (jumping = false)} />
{/if}

<style>
  .heading {
    padding: 18px 28px 12px;
    background: var(--bg);
  }
  .row {
    display: flex;
    align-items: flex-end;
    gap: 10px;
  }
  .crumb {
    margin: 0;
    font-size: 22px;
    font-weight: 600;
    color: var(--heading);
    line-height: 29px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .result {
    color: var(--muted);
    font-size: 12px;
    padding-bottom: 3px;
    white-space: nowrap;
  }
  .spacer {
    flex: 1;
  }
  .fav-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 11px;
    min-height: 28px;
    border-radius: 6px;
    background: var(--btn-bg);
    color: var(--muted);
    border: 1px solid var(--btn-border);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
  }
  .fav-btn:hover {
    background: var(--btn-hover-bg);
    color: var(--text);
  }
  .fav-btn.on {
    color: #f59e0b;
    border-color: color-mix(in srgb, #f59e0b 45%, var(--btn-border));
    background: color-mix(in srgb, #f59e0b 10%, var(--btn-bg));
  }
  .fav-btn.on span {
    color: var(--text);
  }
  .fav-segment {
    display: flex;
    gap: 2px;
    padding: 3px;
    background: var(--input-bg);
    border-radius: 6px;
    white-space: nowrap;
  }
  .fav-seg {
    background: transparent;
    color: var(--muted);
    border-radius: 4px;
    padding: 4px 10px;
    min-height: 22px;
    font-size: 12px;
    font-weight: 500;
  }
  .fav-seg:hover {
    background: transparent;
    color: var(--text);
  }
  .fav-seg.checked {
    background: var(--btn-hover-bg);
    color: var(--text);
  }
  .cnt {
    margin-left: 3px;
    font-size: 11px;
    color: var(--muted);
  }
  .ghost {
    background: transparent;
    color: var(--muted);
  }
  .ghost:hover {
    background: var(--btn-hover-bg);
    color: var(--text);
  }
  .ghost:disabled {
    background: transparent;
    color: var(--disabled-fg);
  }
  .step {
    width: 32px;
    padding: 6px 0;
  }
  .hint {
    margin-top: 4px;
    color: var(--muted);
    font-size: 12px;
  }
</style>
