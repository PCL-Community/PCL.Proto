import { pclText } from '@/api/pclLocale'
import IconDownload from '@/components/icons/header/IconDownload.vue'
import PSvgIcon from '@/components/widget/PSvgIcon.vue'
import { useTaskManager } from '@/stores/task'
import {
  h,
  onUnmounted,
  shallowReactive,
  toValue,
  watch,
  type Component,
  type MaybeRefOrGetter,
} from 'vue'

export enum FloatButtonType {
  DownloadGame,
  TaskManage,
  ModifyInstance,
  ExportInstance,
}

export interface FloatButtonState {
  visible: boolean
  text?: string
  icon?: Component
  title?: string
  type: FloatButtonType
  action?: () => void
}

const floatButtonState = shallowReactive<FloatButtonState>({
  visible: false,
  get text() {
    switch (this.type) {
      case FloatButtonType.DownloadGame:
        return pclText('Download.Install.StartDownload')
      case FloatButtonType.ModifyInstance:
        return pclText('Instance.Install.Action.StartModify')
      case FloatButtonType.ExportInstance:
        return pclText('Instance.Export.StartExport')
      default:
        return undefined
    }
  },
  get icon() {
    return this.type === FloatButtonType.ExportInstance
      ? () => h(PSvgIcon, { name: 'lucide/package', size: 16 })
      : IconDownload
  },
  get title() {
    return this.type === FloatButtonType.TaskManage ? pclText('Main.Title.TaskManager') : undefined
  },
  type: FloatButtonType.DownloadGame,
})

export const useFloatButton = () => {
  const set = (type: FloatButtonType) => {
    floatButtonState.type = type
  }
  return {
    floatButtonState,
    setFloatButton: set,
  }
}

/**
 * Bind a page-owned floating action button and automatically restore the global
 * task-manager button when disabled or unmounted.
 */
export function usePageFloatButton(
  type: MaybeRefOrGetter<FloatButtonType>,
  action: () => void,
  enabled: MaybeRefOrGetter<boolean> = true,
) {
  const release = () => {
    if (floatButtonState.action !== action) return
    floatButtonState.action = undefined
    const hasTasks = useTaskManager().activeTaskCount > 0
    if (hasTasks) floatButtonState.type = FloatButtonType.TaskManage
    floatButtonState.visible = hasTasks
  }

  watch(
    [() => toValue(enabled), () => toValue(type)],
    ([isEnabled, buttonType]) => {
      if (isEnabled) {
        floatButtonState.action = action
        floatButtonState.type = buttonType
        floatButtonState.visible = true
      } else {
        release()
      }
    },
    { immediate: true },
  )

  onUnmounted(release)
  return floatButtonState
}
