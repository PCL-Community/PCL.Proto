<script setup lang="ts">
import { useRouter } from 'vue-router'
import { pclText } from '@/api/pclLocale'
import PButton from '@/components/widget/PButton.vue'
import PEmptyState from '@/components/widget/PEmptyState.vue'

const router = useRouter()
</script>
<template>
  <div class="pcl-page">
    <PEmptyState
      :title="pclText('Instance.Resource.Mod.Disabled.Title')"
      :message="pclText('Instance.Resource.Mod.Disabled.Message')"
    >
      <template #actions>
        <PButton @click="() => router.push('/download/game')" type="tint">{{
          pclText('Instance.Resource.Mod.Disabled.GoDownload')
        }}</PButton>
        <PButton @click="() => router.push('/instance_select')">{{
          pclText('Instance.Resource.Mod.Disabled.SelectInstance')
        }}</PButton>
      </template>
    </PEmptyState>
  </div>
</template>
