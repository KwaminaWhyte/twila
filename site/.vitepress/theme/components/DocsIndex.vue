<script setup lang="ts">
import { computed } from 'vue'
import groups from '../../navigation.json'
const props = defineProps<{ group: string }>()
const selected = computed(() => groups.filter(group => group.title === props.group))
</script>
<template>
  <div class="docs-index">
    <section v-for="group in selected" :key="group.title">
      <div class="docs-grid">
        <a v-for="page in group.items" :key="page.slug" :href="`/docs/${page.slug}`" class="docs-card">
          <span class="docs-card-title">{{ page.title }}</span>
          <span v-if="page.coming" class="pill">Coming later</span>
          <span class="docs-card-description">{{ page.description }}</span>
        </a>
      </div>
    </section>
  </div>
</template>
