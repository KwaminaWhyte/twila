<script setup lang="ts">
import { ref } from 'vue'
const props = defineProps<{ label: string; tabs?: string[] }>()
const selected = ref(0)
function move(event: KeyboardEvent, index: number) {
  if (!props.tabs) return
  let next = index
  if (event.key === 'ArrowRight') next = (index + 1) % props.tabs.length
  else if (event.key === 'ArrowLeft') next = (index - 1 + props.tabs.length) % props.tabs.length
  else if (event.key === 'Home') next = 0
  else if (event.key === 'End') next = props.tabs.length - 1
  else return
  event.preventDefault()
  selected.value = next
  const parent = (event.currentTarget as HTMLElement).parentElement
  ;(parent?.querySelectorAll('button')[next] as HTMLButtonElement)?.focus()
}
</script>

<template>
  <div class="code-window">
    <div class="code-toolbar">
      <div class="window-dots" aria-hidden="true"><i></i><i></i><i></i></div>
      <div v-if="tabs" role="tablist" :aria-label="label" class="code-tabs">
        <button v-for="(tab, index) in tabs" :id="`${label}-tab-${index}`" :key="tab" role="tab" :aria-selected="selected === index" :aria-controls="`${label}-panel-${index}`" :tabindex="selected === index ? 0 : -1" @click="selected = index" @keydown="move($event, index)">{{ tab }}</button>
      </div>
      <span v-else class="code-file">{{ label }}</span>
      <span class="code-language">{{ label === 'terminal' ? 'diagnostic' : '.twl' }}</span>
    </div>
    <template v-if="tabs">
      <div v-for="(_, index) in tabs" :id="`${label}-panel-${index}`" :key="index" role="tabpanel" :aria-labelledby="`${label}-tab-${index}`" :hidden="selected !== index" tabindex="0" class="code-body"><slot :name="`panel-${index}`" /></div>
    </template>
    <div v-else class="code-body"><slot /></div>
  </div>
</template>
