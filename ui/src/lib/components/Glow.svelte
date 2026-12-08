<script lang="ts">
  import { onDestroy, untrack } from 'svelte'

  /** offset: 독을 숨기며 내려간 거리. 빛도 독 밑에 깔린 채로 같이 내려간다. */
  let { active = false, offset = 0 }: { active?: boolean; offset?: number } = $props()

  let el: HTMLDivElement | undefined = $state()
  let mounted = $state(false)
  let shown = $state(false)
  let breathing = $state(false)

  let rafId = 0
  let breatheTimer: ReturnType<typeof setTimeout> | undefined
  let unmountTimer: ReturnType<typeof setTimeout> | undefined

  function clearTimers() {
    cancelAnimationFrame(rafId)
    clearTimeout(breatheTimer)
    clearTimeout(unmountTimer)
  }

  $effect(() => {
    const isActive = active
    untrack(() => {
      clearTimers()
      if (isActive) {
        // 비활성 상태에서 opacity: 0 레이어를 유지하지 않고 시작할 때 새로 마운트해
        // 창모드 초기 레이아웃·컴포지터 어긋남을 막는다.
        const alreadyMounted = mounted
        mounted = true
        breathing = false
        const reveal = () => {
          // 마운트 직후 현재 .stage 크기로 레이아웃을 확정하고 페이드인을 시작한다.
          void el?.getBoundingClientRect()
          shown = true
          breatheTimer = setTimeout(() => {
            breathing = true
          }, 420)
        }
        if (alreadyMounted) {
          reveal()
        } else {
          rafId = requestAnimationFrame(reveal)
        }
      } else if (mounted) {
        breathing = false
        shown = false
        const reduced =
          typeof document !== 'undefined' && 'reduceMotion' in document.documentElement.dataset
        unmountTimer = setTimeout(
          () => {
            mounted = false
          },
          reduced ? 0 : 560,
        )
      }
    })
  })

  onDestroy(clearTimers)
</script>

<!-- 받는 동안 바닥에서 번지는 빛 (glow.py). 켜질 때 420ms, 꺼질 때 520ms, 켜진 뒤엔 2.6초 주기로 숨쉰다. -->
{#if mounted}
  <div
    bind:this={el}
    class="glow"
    class:shown
    class:breathing
    aria-hidden="true"
    style:bottom="{-offset}px"
  ></div>
{/if}

<style>
  .glow {
    position: absolute;
    left: 0;
    right: 0;
    width: 100%;
    height: 260px;
    z-index: 1;
    pointer-events: none;
    opacity: 0;
    background: linear-gradient(
      to top,
      rgba(139, 92, 246, 0.26) 0%,
      rgba(139, 92, 246, 0.13) 38%,
      rgba(139, 92, 246, 0.04) 72%,
      rgba(139, 92, 246, 0) 100%
    );
    /* 독과 같은 곡선·시간으로 움직인다 (Dock .space). */
    transition:
      opacity 520ms cubic-bezier(0.215, 0.61, 0.355, 1),
      bottom 260ms cubic-bezier(0.215, 0.61, 0.355, 1);
  }
  .glow.shown {
    opacity: 1;
    transition:
      opacity 420ms cubic-bezier(0.215, 0.61, 0.355, 1),
      bottom 260ms cubic-bezier(0.215, 0.61, 0.355, 1);
  }
  .glow.breathing {
    animation: breathe 2600ms ease-in-out infinite;
  }
  @keyframes breathe {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.72;
    }
  }
  /* 어두운 바탕에서는 같은 알파가 묻힌다 (1.5배). */
  :global(:root[data-theme='dark']) .glow {
    background: linear-gradient(
      to top,
      rgba(167, 139, 250, 0.39) 0%,
      rgba(167, 139, 250, 0.195) 38%,
      rgba(167, 139, 250, 0.06) 72%,
      rgba(167, 139, 250, 0) 100%
    );
  }
  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .glow {
      background: linear-gradient(
        to top,
        rgba(167, 139, 250, 0.39) 0%,
        rgba(167, 139, 250, 0.195) 38%,
        rgba(167, 139, 250, 0.06) 72%,
        rgba(167, 139, 250, 0) 100%
      );
    }
  }
  :global(:root[data-reduce-motion]) .glow.breathing {
    animation: none;
  }
</style>
