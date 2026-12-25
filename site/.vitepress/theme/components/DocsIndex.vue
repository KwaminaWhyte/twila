<script setup lang="ts">
import { computed } from 'vue'
import groups from '../../navigation.json'
const props = defineProps<{ group: string }>()
const selected = computed(() => groups.filter(group => group.title === props.group))
</script>
<template>
  <template v-for="group in selected" :key="group.title">
    <dl class="docs-list">
      <div v-for="page in group.items" :key="page.slug">
        <dt><a :href="`/docs/${page.slug}`">{{ page.title }}</a><span v-if="page.coming" class="pill">Coming later</span></dt>
        <dd>{{ page.description }}</dd>
      </div>
    </dl>
  </template>
</template>
