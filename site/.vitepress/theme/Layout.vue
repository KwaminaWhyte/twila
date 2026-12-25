<script setup lang="ts">
import DefaultTheme from 'vitepress/theme'
import settings from '../../site.config.json'
import Wordmark from './components/Wordmark.vue'
const { Layout } = DefaultTheme
</script>

<template>
  <Layout>
    <template #nav-bar-title-before><Wordmark :linked="false" /></template>
    <template #doc-before><p class="docs-status">{{ settings.status.summary }}</p></template>
    <template #not-found><main class="not-found"><h1>Page not found</h1><p>It may have moved. Try the search, or start from the <a href="/docs/">documentation</a>.</p></main></template>
  </Layout>
</template>
