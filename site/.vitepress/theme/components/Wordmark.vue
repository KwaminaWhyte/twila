<script setup lang="ts">
import settings from '../../../site.config.json'
withDefaults(defineProps<{ linked?: boolean }>(), { linked: true })
</script>

<template>
  <component :is="linked ? 'a' : 'span'" class="wordmark" :href="linked ? '/' : undefined" :role="linked ? undefined : 'img'" :aria-label="linked ? `${settings.name} home` : settings.name">
    <svg class="woven-mark" viewBox="0 0 32 32" aria-hidden="true">
      <path fill="#F2B705" d="M0 0h32v8H0zM0 24h32v8H0zM12 0h8v32h-8z" />
      <path fill="#1E7B4A" d="M0 12h32v8H0zM0 0h8v32H0z" />
      <path fill="#C1272D" d="M24 0h8v32h-8zM12 12h8v8h-8z" />
      <path fill="#121212" d="M0 12h8v8H0zM24 0h8v8h-8zM12 24h8v8h-8z" />
    </svg>
    <svg class="wordmark-text" viewBox="0 0 160 42" aria-hidden="true"><text x="0" y="32" fill="currentColor" font-family="system-ui, sans-serif" font-size="34" font-weight="600" letter-spacing="-0.7">{{ settings.name }}</text></svg>
  </component>
</template>
