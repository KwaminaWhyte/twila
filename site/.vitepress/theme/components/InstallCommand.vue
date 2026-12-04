<script setup lang="ts">
import settings from '../../../site.config.json'
</script>
<template>
  <div class="install-command"><code v-if="settings.installCommand">{{ settings.installCommand }}</code><span v-else>Install command <span class="pill">Coming with the alpha</span></span></div>
</template>
