<script setup lang="ts">
import { computed } from 'vue'
import groups from '../../examples.json'

type Example = { slug: string, title: string, description: string, level?: string, file?: string, image?: string, features?: string[] }

// With no group: one card per whole example (the items with a level). With a group: that group's pages.
const props = defineProps<{ group?: string }>()
const items = computed<Example[]>(() => props.group
  ? (groups.find(group => group.title === props.group)?.items ?? []).filter(item => item.slug)
  : groups.flatMap(group => group.items as Example[]).filter(item => item.level))
const href = (item: Example) => item.slug ? `/examples/${item.slug}` : '/examples'
const command = (item: Example) => item.file?.startsWith('examples/packages/') ? `twila check ${item.file.replace(/\/lib\.twl$/, '')}` : `twila dev --web ${item.file}`
</script>
<template>
  <div :class="group ? 'docs-grid' : 'example-grid'">
    <template v-if="group">
      <a v-for="item in items" :key="item.slug" :href="href(item)" class="docs-card">
        <span class="docs-card-title">{{ item.title }}</span>
        <span class="docs-card-description">{{ item.description }}</span>
      </a>
    </template>
    <template v-else>
      <a v-for="item in items" :key="item.slug" :href="href(item)" class="example-card">
        <span class="example-card-shot" aria-hidden="true">
          <img v-if="item.image" :src="item.image" alt="" loading="lazy" width="390" height="744">
          <span v-else class="example-card-noshot">{{ item.slug === 'dodge' ? 'Game: runs on a phone' : 'Package: no screen' }}</span>
        </span>
        <span class="example-card-body">
          <span class="example-card-head"><span class="example-card-title">{{ item.title }}</span><span class="pill" :class="`level-${item.level?.toLowerCase().replace(/ /g, '-')}`">{{ item.level }}</span></span>
          <span class="docs-card-description">{{ item.description }}</span>
          <span class="example-card-features"><code v-for="feature in item.features" :key="feature">{{ feature }}</code></span>
          <span class="example-card-run"><code>{{ command(item) }}</code></span>
        </span>
      </a>
    </template>
  </div>
</template>
