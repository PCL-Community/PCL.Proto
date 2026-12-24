<script setup lang="ts">
import PCard from './PCard.vue'

defineProps<{
  title: string
  message?: string
}>()
</script>

<template>
  <PCard hide-title class="pcl-empty-state-card">
    <div class="pcl-empty-state">
      <h2 class="pcl-empty-state-title">{{ title }}</h2>
      <div class="pcl-divider" aria-hidden="true" />
      <p v-if="message || $slots.default" class="pcl-empty-state-message">
        <slot>{{ message }}</slot>
      </p>
      <div v-if="$slots.actions" class="pcl-empty-state-actions">
        <slot name="actions" />
      </div>
    </div>
  </PCard>
</template>
