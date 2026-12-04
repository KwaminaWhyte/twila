import { nextTick, onMounted, onUnmounted, watch } from 'vue'
import { useData } from 'vitepress'

/** Motion is progressive: without JavaScript or with reduced motion, content stays visible. */
export function useSiteMotion() {
  const { page } = useData()
  let observer: IntersectionObserver | undefined
  let preference: MediaQueryList | undefined
  let frame = 0
  let routeFrame = 0
  let mounted = false
  let generation = 0
  const targets = [
    '.landing .section-heading > *', '.landing .split-heading > div > *',
    '.landing .split-heading > p', '.landing .principle-card',
    '.landing .demo-grid > .code-window', '.landing .split-section > .code-window',
    '.landing .feature-stack article', '.landing .notes-stack article',
    '.landing .three-grid article', '.landing .status-grid article', '.landing .closing > *',
    '.VPDoc .docs-card', '.VPDoc .welcome-card', '.VPDoc .vp-doc > h2',
    '.VPDoc .vp-doc > div[class*="language-"]'
  ].join(',')

  function updateScroll() {
    frame = 0
    const root = document.documentElement
    const distance = root.scrollHeight - window.innerHeight
    root.style.setProperty('--reading-progress', String(distance > 0 ? Math.min(1, Math.max(0, window.scrollY / distance)) : 0))
    const shift = preference?.matches ? 0 : Math.min(window.scrollY, 900)
    root.style.setProperty('--hero-drift', `${shift * .1}px`)
    root.style.setProperty('--hero-turn', `${shift * -.003}deg`)
    root.classList.toggle('has-scrolled', window.scrollY > 24)
  }

  function scheduleScroll() {
    if (!frame) frame = requestAnimationFrame(updateScroll)
  }

  async function observePage() {
    const version = ++generation
    observer?.disconnect()
    await nextTick()
    if (!mounted || version !== generation) return
    document.querySelectorAll<HTMLElement>('[data-reveal]').forEach(element => {
      element.removeAttribute('data-reveal')
      element.style.removeProperty('--reveal-delay')
    })
    if (!preference?.matches) {
      observer = new IntersectionObserver(entries => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.setAttribute('data-reveal', 'visible')
            observer?.unobserve(entry.target)
          }
        }
      }, { threshold: .08, rootMargin: '0px 0px -32px 0px' })
      document.querySelectorAll<HTMLElement>(targets).forEach((element, index) => {
        // Do not delay initial content, anchor destinations or anything already passed.
        if (element.getBoundingClientRect().top < window.innerHeight - 24) return
        element.style.setProperty('--reveal-delay', `${(index % 3) * 65}ms`)
        element.setAttribute('data-reveal', 'pending')
        observer?.observe(element)
      })
    }
    scheduleScroll()
  }

  function revealFocus(event: FocusEvent) {
    if (!(event.target instanceof Element)) return
    event.target.closest('[data-reveal="pending"]')?.setAttribute('data-reveal', 'visible')
  }

  function movePointer(event: PointerEvent) {
    if (preference?.matches || event.pointerType !== 'mouse' || !(event.target instanceof Element)) return
    const card = event.target.closest<HTMLElement>('.docs-card, .welcome-card, .principle-card, .three-grid article')
    if (!card) return
    const rect = card.getBoundingClientRect()
    card.style.setProperty('--pointer-x', `${event.clientX - rect.left}px`)
    card.style.setProperty('--pointer-y', `${event.clientY - rect.top}px`)
  }

  const stopWatching = watch(() => page.value.relativePath, () => {
    if (!mounted) return
    cancelAnimationFrame(routeFrame)
    routeFrame = requestAnimationFrame(() => { void observePage() })
  }, { flush: 'post' })

  onMounted(() => {
    mounted = true
    preference = window.matchMedia('(prefers-reduced-motion: reduce)')
    preference.addEventListener('change', observePage)
    window.addEventListener('scroll', scheduleScroll, { passive: true })
    window.addEventListener('resize', scheduleScroll, { passive: true })
    document.addEventListener('pointermove', movePointer, { passive: true })
    document.addEventListener('focusin', revealFocus)
    void observePage()
  })

  onUnmounted(() => {
    mounted = false
    generation++
    stopWatching()
    observer?.disconnect()
    cancelAnimationFrame(frame)
    cancelAnimationFrame(routeFrame)
    preference?.removeEventListener('change', observePage)
    window.removeEventListener('scroll', scheduleScroll)
    window.removeEventListener('resize', scheduleScroll)
    document.removeEventListener('pointermove', movePointer)
    document.removeEventListener('focusin', revealFocus)
    document.querySelectorAll('[data-reveal]').forEach(element => element.removeAttribute('data-reveal'))
  })
}
