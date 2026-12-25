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
  <dl v-if="group" class="docs-list">
    <div v-for="item in items" :key="item.slug"><dt><a :href="href(item)">{{ item.title }}</a></dt><dd>{{ item.description }}</dd></div>
  </dl>
  <ul v-else class="example-list">
    <li v-for="item in items" :key="item.slug">
      <img v-if="item.image" class="shot" :src="item.image" alt="" loading="lazy" width="390" height="744">
      <div>
        <p class="example-title"><a :href="href(item)">{{ item.title }}</a> <span v-if="item.level === 'Complete app'">Complete app</span></p>
        <p>{{ item.description }}</p>
        <p class="example-features">Uses {{ item.features?.join(', ') }}</p>
        <p><code>{{ command(item) }}</code></p>
      </div>
    </li>
  </ul>
</template>
