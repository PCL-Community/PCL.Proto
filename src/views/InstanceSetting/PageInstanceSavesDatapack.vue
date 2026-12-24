<script setup lang="ts">
import { useRoute, useRouter } from 'vue-router'
import { showUnavailable } from '@/util/showUnavailable'
import { pclText } from '@/api/pclLocale'
import { usePageSettings } from '@/composables/usePageSettings'
import PButton from '@/components/widget/PButton.vue'
import PCard from '@/components/widget/PCard.vue'
import PEmptyState from '@/components/widget/PEmptyState.vue'
import PLoading from '@/components/widget/PLoading.vue'
import PSearchBox from '@/components/widget/PSearchBox.vue'
import PIconTextButton from '@/components/widget/PIconTextButton.vue'
import PSelectionToolbar from '@/components/widget/PSelectionToolbar.vue'
import PLocalModItem from '@/components/widget/PLocalModItem.vue'
import { computed, ref, watch } from 'vue'
import PComboBox from '@/components/widget/PComboBox.vue'
import { useInstanceResources } from '@/composables/useInstanceResources'
import { useResourceSelection } from '@/composables/useResourceSelection'
import { useSelectedInstance } from '@/stores/gameLaunch'

const route = useRoute()
const router = useRouter()
const instance = useSelectedInstance()
const { values } = usePageSettings('PageInstanceSavesDatapack', {
  filter: 'All',
})
const query = ref<string>()
const selectedSave = ref<string | undefined>(
  route.query.id ? String(route.query.id).split(/[\\/]/).pop() || undefined : undefined,
)
const saveList = useInstanceResources({ kind: () => 'save' })
const saveOptions = computed(() =>
  saveList.items.value.map((entry) => ({ key: entry.name, text: entry.name })),
)
function downloadDatapacks() {
  const directory = instance.instance_info?.directory
  if (!directory || !saveOptions.value.some((option) => option.key === selectedSave.value)) return
  void router.push({
    path: '/download/datapack',
    query: { instance: 'selected', targetInstance: directory, save: selectedSave.value },
  })
}
watch(saveOptions, (options) => {
  if (!selectedSave.value && options.length) selectedSave.value = options[0]?.key
})

const resources = useInstanceResources({
  kind: () => 'datapack',
  save: () => selectedSave.value,
  messages: {
    deleted: 'Instance.Saves.Datapack.Delete.RecycleSingle',
    deletedMultiple: 'Instance.Saves.Datapack.Delete.RecycleMultiple',
    deleteFailed: 'Instance.Saves.Datapack.Delete.FileOccupied',
    toggleFailed: 'Instance.Saves.Datapack.ToggleWarning',
  },
})
const loading = computed(() => saveList.loading.value || resources.loading.value)
const datapacks = computed(() =>
  resources.items.value.map((entry) => ({
    id: entry.path,
    name: entry.name,
    description: entry.description || (entry.size ? `${Math.round(entry.size / 1024)} KB` : ''),
    icon: entry.iconData,
    enabled: entry.enabled,
    size: entry.size,
    created: entry.created,
    updatable: false,
    error: false,
  })),
)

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
watch(selectedSave, () => selected.value.clear())

const visibleDatapacks = computed(() => {
  const needle = query.value?.toLowerCase() ?? ''
  return datapacks.value
    .filter((pack) => {
      const matches = `${pack.name} ${pack.description || ''}`.toLowerCase().includes(needle)
      const filter = values.filter
      return (
        matches &&
        (filter === 'All' ||
          (filter === 'Enabled' && pack.enabled) ||
          (filter === 'Disabled' && !pack.enabled))
      )
    })
    .sort((a, b) =>
      sort.value === 'FileSize'
        ? b.size - a.size || a.name.localeCompare(b.name)
        : sort.value === 'AddTime'
          ? b.created - a.created || a.name.localeCompare(b.name)
          : a.name.localeCompare(b.name),
    )
})
</script>
<template>
  <div class="pcl-page">
    <PLoading v-if="loading" :loading-text="pclText('Instance.Resource.Datapack.Loading')" />
    <template v-else>
      <PCard :title="pclText('Instance.Saves.Info.LevelName')" body-layout="stack">
        <PComboBox v-model="selectedSave" :options="saveOptions" />
      </PCard>
      <template v-if="datapacks.length">
        <PSearchBox v-model="query" :placeholder="pclText('Instance.Resource.Search.Hint')" />
        <PCard hide-title>
          <div class="datapack-actions pcl-button-row">
            <PButton @click="resources.openFolder()" type="tint">{{
              pclText('Common.Action.OpenFolder')
            }}</PButton>
            <PButton @click="resources.importFiles()">{{
              pclText('Instance.Resource.InstallFromFiles')
            }}</PButton>
            <PButton @click="downloadDatapacks" :disabled="!selectedSave">{{
              pclText('Instance.Resource.Datapack.DownloadNew')
            }}</PButton>
            <PButton @click="() => visibleDatapacks.forEach((pack) => selected.add(pack.id))">{{
              pclText('Instance.Resource.SelectAll')
            }}</PButton>
            <PButton
              :title="pclText('Instance.Resource.Datapack.ExportInfo.ToolTip')"
              @click="showUnavailable"
              >{{ pclText('Instance.Resource.ExportInfo') }}</PButton
            >
          </div>
        </PCard>
        <PCard hide-title class="datapack-list-card">
          <div class="datapack-filter">
            <div>
              <button
                v-for="filter in ['All', 'Enabled', 'Disabled']"
                :key="filter"
                type="button"
                class="pcl-chip"
                :class="{ active: values.filter === filter }"
                @click="values.filter = filter"
              >
                {{ pclText(`Instance.Resource.Filter.${filter}`) }}
              </button>
            </div>
            <PIconTextButton icon="lucide/arrow-up-down" @click="chooseSort">{{
              pclText('Instance.Resource.Sort.Text', [pclText(`Instance.Resource.Sort.${sort}`)])
            }}</PIconTextButton>
          </div>
          <div class="datapack-list">
            <PLocalModItem
              v-for="pack in visibleDatapacks"
              :key="pack.id"
              :id="pack.id"
              :title="pack.name"
              :description="pack.description"
              :icon="pack.icon"
              :enabled="pack.enabled"
              :selected="selected.has(pack.id)"
              togglable
              @select="(checked) => select(pack.id, checked)"
              @toggle="toggleItem(pack.id)"
              @open="resources.openFolder()"
              @info="showUnavailable()"
              @remove="
                () => {
                  const entry = resources.items.value.find((item) => item.path === pack.id)
                  if (entry) void resources.remove([entry])
                }
              "
            />
            <p v-if="!visibleDatapacks.length" class="pcl-empty">
              {{ pclText('Download.Comp.List.NoMatchingResults') }}
            </p>
          </div>
        </PCard>
      </template>
      <PEmptyState
        v-if="!datapacks.length"
        :title="pclText('Instance.Resource.Datapack.Empty.Title')"
        :message="pclText('Instance.Resource.Datapack.Empty.Description')"
      >
        <template #actions>
          <PButton @click="resources.importFiles()" type="tint">{{
            pclText('Instance.Resource.InstallFromFiles')
          }}</PButton>
          <PButton @click="downloadDatapacks" :disabled="!selectedSave">{{
            pclText('Instance.Resource.Datapack.DownloadNew')
          }}</PButton>
          <PButton @click="resources.openFolder()">{{
            pclText('Common.Action.OpenFolder')
          }}</PButton>
        </template>
      </PEmptyState>
    </template>
    <PSelectionToolbar :count="selected.size">
      <PIconTextButton
        v-for="action in selectionActions"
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
.datapack-actions {
  padding: 15px;
}

.datapack-actions :deep(button) {
  min-width: 110px;
  padding: 7px 13px;
}

.datapack-list-card {
  min-height: 55px;
}

.datapack-filter {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px;
  padding: 15px 15px 0;
}

.datapack-list {
  display: flex;
  flex-direction: column;
  padding: 8px 20px 20px;
}
</style>
