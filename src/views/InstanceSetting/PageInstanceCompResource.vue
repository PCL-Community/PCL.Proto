<script setup lang="ts">
import { useRoute, useRouter } from 'vue-router'
import { showUnavailable } from '@/util/showUnavailable'
import { pclFormatLocale, pclText } from '@/api/pclLocale'
import PButton from '@/components/widget/PButton.vue'
import PCard from '@/components/widget/PCard.vue'
import PEmptyState from '@/components/widget/PEmptyState.vue'
import { computed, ref, watch } from 'vue'
import PLocalModItem from '@/components/widget/PLocalModItem.vue'
import PSearchBox from '@/components/widget/PSearchBox.vue'
import PLoading from '@/components/widget/PLoading.vue'
import PHint from '@/components/widget/PHint.vue'
import PIconTextButton from '@/components/widget/PIconTextButton.vue'
import PSelectionToolbar from '@/components/widget/PSelectionToolbar.vue'
import { useModal } from '@/composables/useModal'
import { resourceUrl, useInstanceResources } from '@/composables/useInstanceResources'
import { useResourceSelection } from '@/composables/useResourceSelection'
import type { InstanceResourceKind } from '@/api/instanceResources'

const route = useRoute()
const router = useRouter()
const kind = computed<InstanceResourceKind>(() => {
  switch (route.meta.resourceType) {
    case 'ResourcePack':
      return 'resourcepack'
    case 'Shader':
      return 'shader'
    case 'Schematic':
      return 'schematic'
    default:
      return 'mod'
  }
})
const resources = useInstanceResources({ kind: () => kind.value })
// Schematic users are shown the list; unsupported mods surface through the filter instead.
const schematicAvailable = true
const query = ref<string>()
const filter = ref('All')
const {
  selected,
  sort,
  selectionActions,
  chooseSort,
  select,
  toggleItem,
  runSelection,
  selectionDisabled,
} = useResourceSelection(resources)
watch(kind, () => {
  selected.value.clear()
  filter.value = 'All'
  query.value = undefined
})

function formatSize(size: number) {
  if (!size) return ''
  if (size < 1024 * 1024) return `${Math.max(1, Math.round(size / 1024))} KB`
  return `${(size / 1024 / 1024).toFixed(1)} MB`
}

function formatDate(seconds: number) {
  if (!seconds) return ''
  return new Date(seconds * 1000).toLocaleDateString(pclFormatLocale.value)
}

const items = computed(() =>
  resources.items.value.map((entry) => {
    const fileName = entry.name.replace(/\.(jar|zip|litemod)$/i, '')
    const detail =
      entry.displayName || entry.description
        ? [fileName, entry.description?.replace(/\s+/g, ' ')].filter(Boolean).join(': ')
        : [formatSize(entry.size), formatDate(entry.modified)].filter(Boolean).join(' · ')
    return {
      id: entry.path,
      title: entry.displayName || fileName,
      description: detail,
      enabled: entry.enabled,
      icon: entry.iconData || resourceUrl(entry.token),
      version: entry.version,
      fileName: entry.name,
      size: entry.size,
      created: entry.created,
    }
  }),
)

// 筛选计数只统计搜索命中的条目，口径与 CE 一致
const searchedItems = computed(() => {
  const needle = query.value?.toLowerCase() ?? ''
  return items.value.filter((item) =>
    `${item.title} ${item.description || ''}`.toLowerCase().includes(needle),
  )
})
const filterOptions = computed(() => {
  const total = searchedItems.value.length
  const enabled = searchedItems.value.filter((item) => item.enabled !== false).length
  const disabled = total - enabled
  return [
    { key: 'All', count: total, visible: true },
    { key: 'Enabled', count: enabled, visible: enabled > 0 && enabled < total },
    { key: 'Disabled', count: disabled, visible: disabled > 0 },
  ]
})
function filterLabel(option: { key: string; count: number }) {
  if (option.key === 'All' && query.value) return pclText('Instance.Resource.Filter.SearchResult')
  return pclText(`Instance.Resource.Filter.${option.key}WithCount`, [option.count])
}

const visibleItems = computed(() => {
  const matched = searchedItems.value.filter(
    (item) =>
      filter.value === 'All' ||
      (filter.value === 'Enabled' && item.enabled !== false) ||
      (filter.value === 'Disabled' && item.enabled === false),
  )
  return [...matched].sort((a, b) => {
    if (sort.value === 'FileSize') return b.size - a.size || a.title.localeCompare(b.title)
    if (sort.value === 'AddTime') return b.created - a.created || a.title.localeCompare(b.title)
    return (sort.value === 'FileName' ? a.fileName : a.title).localeCompare(
      sort.value === 'FileName' ? b.fileName : b.title,
    )
  })
})

function removeItem(id: string) {
  const entry = resources.items.value.find((item) => item.path === id)
  if (entry) {
    selected.value.delete(id)
    void resources.remove([entry])
  }
}
function showInfo(id: string) {
  const entry = resources.items.value.find((item) => item.path === id)
  if (!entry) return
  const modal = useModal()
  void modal.alert({
    title: entry.displayName || entry.name,
    content: [entry.version, entry.description, entry.name, formatSize(entry.size)]
      .filter(Boolean)
      .join('\n'),
    confirmText: pclText('Common.Action.Close'),
  })
}
function downloadResources() {
  const category = String(route.meta.downloadType || 'mod')
  return router.push({
    path: `/download/${category === 'schematic' ? 'mod' : category}`,
    query: { instance: 'selected' },
  })
}

const loading = computed(() => resources.loading.value)
const error = computed(() => resources.error.value)
</script>
<template>
  <div class="pcl-page">
    <PLoading v-if="loading" :loading-text="pclText('Instance.Resource.Loading')" />
    <template v-else>
      <PEmptyState
        v-if="route.meta.resourceType === 'Schematic' && !schematicAvailable"
        :title="pclText('Instance.Resource.Schematic.Unavailable.Title')"
        :message="pclText('Instance.Resource.Schematic.Unavailable.Message')"
      >
        <template #actions>
          <PButton type="tint" @click="downloadResources">{{
            pclText('Instance.Resource.Schematic.DownloadMod')
          }}</PButton>
          <PButton @click="() => router.push('/instance_select')">{{
            pclText('Instance.Resource.Mod.Disabled.SelectInstance')
          }}</PButton>
        </template>
      </PEmptyState>
      <template v-else>
        <template v-if="items.length && !error">
          <PSearchBox v-model="query" :placeholder="pclText('Instance.Resource.Search.Hint')" />
          <PCard hide-title class="resource-manage"
            ><div class="resource-actions">
              <PButton
                v-for="action in [
                  {
                    id: 'BtnManageOpen',
                    key: 'Common.Action.OpenFolder',
                    run: () => resources.openFolder(),
                  },
                  {
                    id: 'BtnManageInstall',
                    key: 'Instance.Resource.InstallFromFiles',
                    run: () => resources.importFiles(),
                  },
                  {
                    id: 'BtnManageDownload',
                    key: 'Instance.Resource.DownloadNew',
                    run: downloadResources,
                  },
                  {
                    id: 'BtnManageSelectAll',
                    key: 'Instance.Resource.SelectAll',
                    run: () => visibleItems.forEach((item) => selected.add(item.id)),
                  },
                  {
                    id: 'BtnManageInfoExport',
                    key: 'Instance.Resource.ExportInfo',
                    run: showUnavailable,
                  },
                ]"
                :key="action.id"
                :type="action.id === 'BtnManageOpen' ? 'tint' : 'default'"
                @click="action.run()"
                >{{ pclText(action.key) }}</PButton
              ><PButton
                v-if="kind === 'mod'"
                :title="pclText('Instance.Resource.Mod.JarInJar.Entry.ToolTip')"
                @click="router.push('/instance_setting/mod/jarinjar')"
                >{{ pclText('Instance.Resource.Mod.JarInJar.Entry') }}</PButton
              >
            </div></PCard
          >
          <PCard hide-title
            ><div class="resource-actions">
              <div class="resource-filter">
                <button
                  v-for="option in filterOptions"
                  v-show="option.visible || filter === option.key"
                  :key="option.key"
                  type="button"
                  class="pcl-chip"
                  :class="{ active: filter === option.key }"
                  @click="filter = option.key"
                >
                  {{ filterLabel(option) }}
                </button>
              </div>
              <PIconTextButton icon="lucide/arrow-up-down" @click="chooseSort">{{
                pclText('Instance.Resource.Sort.Text', [pclText(`Instance.Resource.Sort.${sort}`)])
              }}</PIconTextButton>
            </div>
            <div class="resource-list">
              <PLocalModItem
                v-for="item in visibleItems"
                :key="item.id"
                v-bind="item"
                :togglable="kind === 'mod'"
                :selected="selected.has(item.id)"
                @select="(value) => select(item.id, value)"
                @toggle="toggleItem(item.id)"
                @update="showUnavailable()"
                @info="showInfo(item.id)"
                @open="resources.openFolder()"
                @remove="removeItem(item.id)"
              />
              <p v-if="!visibleItems.length" class="pcl-empty">
                {{ pclText('Download.Comp.List.NoMatchingResults') }}
              </p>
            </div></PCard
          >
        </template>
        <PHint v-if="error" severity="error" class="resource-status"
          >{{ error
          }}<PButton inline @click="resources.refresh()">{{
            pclText('Common.Action.Refresh')
          }}</PButton></PHint
        >
        <PEmptyState
          v-if="!error && !items.length"
          :title="pclText('Instance.Resource.Empty.Title')"
          :message="pclText('Instance.Resource.Empty.Description')"
        >
          <template #actions>
            <PButton @click="resources.importFiles()" type="tint">{{
              pclText('Instance.Resource.InstallFromFiles')
            }}</PButton>
            <PButton @click="downloadResources">{{
              pclText('Instance.Resource.DownloadNew')
            }}</PButton>
            <PButton @click="resources.openFolder()">{{
              pclText('Common.Action.OpenFolder')
            }}</PButton>
          </template>
        </PEmptyState>
      </template>
    </template>
    <PSelectionToolbar :count="selected.size">
      <PIconTextButton
        v-for="action in selectionActions.filter(
          (action) =>
            (kind === 'mod' || !['Enable', 'Disable'].includes(action.id)) &&
            (kind !== 'schematic' || !['Update', 'Favorites', 'Share'].includes(action.id)),
        )"
        :key="action.id"
        :icon="`lucide/${action.icon}`"
        :disabled="selectionDisabled(action.id)"
        @click="runSelection(action.id)"
        >{{ pclText(action.key) }}</PIconTextButton
      ><PIconTextButton icon="lucide/x" @click="() => selected.clear()">{{
        pclText('Instance.Resource.CancelSelection')
      }}</PIconTextButton>
    </PSelectionToolbar>
  </div>
</template>

<style scoped>
.resource-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 15px;
  padding: 15px;
}
.resource-manage .resource-actions :deep(button) {
  min-width: 110px;
  min-height: 34px;
}
.resource-filter {
  display: flex;
  align-items: center;
  margin-right: auto;
}
.resource-list {
  padding: 0 20px 20px;
}
</style>
