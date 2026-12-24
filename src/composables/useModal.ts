import { computed, ref, type Ref } from 'vue'
import { pclText } from '@/api/pclLocale'
import {
  type ModalAlertOptions,
  type ModalApi,
  type ModalConfirmOptions,
  type ModalOptions,
  type ModalPromptOptions,
  type ModalResult,
} from '@/types/modal'

const state = ref<{ isOpen: boolean; options: ModalOptions }>({ isOpen: false, options: {} })

const resolvePromise: Ref<((value: ModalResult) => void) | null> = ref(null)
const inputValue = ref<string>()
const selectedValue = ref<string>()

export function useModal(): ModalApi {
  const open = (options: ModalOptions): Promise<ModalResult> => {
    state.value.options = options
    state.value.isOpen = true
    inputValue.value = options.defaultInputText
    selectedValue.value = undefined

    return new Promise((resolve) => {
      resolvePromise.value = resolve
    })
  }

  const close = (confirmed: boolean = false): void => {
    state.value.isOpen = false
    if (resolvePromise.value) {
      resolvePromise.value({
        confirmed,
        input: inputValue.value,
        selected: selectedValue.value,
      })
      resolvePromise.value = null
    }
  }

  const confirm = async (options: ModalConfirmOptions): Promise<boolean> => {
    const result = await open({
      title: options.title ?? pclText('Common.Dialog.Title'),
      content: options.content,
      width: options.width,
      buttons: [
        {
          content: options.confirmText ?? pclText('Common.Action.Confirm'),
          type: options.confirmType ?? 'tint',
          operation: () => close(true),
        },
        {
          content: options.cancelText ?? pclText('Common.Action.Cancel'),
          operation: () => close(false),
        },
      ],
    })
    return result.confirmed
  }

  const alert = async (options: ModalAlertOptions): Promise<void> => {
    await open({
      title: options.title ?? pclText('Common.Dialog.Title'),
      content: options.content,
      width: options.width,
      buttons: [
        {
          content: options.confirmText ?? pclText('Common.Action.Confirm'),
          type: 'tint',
          operation: () => close(true),
        },
      ],
    })
  }

  const prompt = async (options: ModalPromptOptions): Promise<string | null> => {
    const result = await open({
      title: options.title,
      content: options.content,
      showInput: true,
      defaultInputText: options.defaultInputText,
      width: options.width,
      buttons: [
        {
          content: options.confirmText ?? pclText('Common.Action.Confirm'),
          type: 'tint',
          operation: () => {
            if (!options.validate || options.validate(inputValue.value)) {
              close(true)
            }
          },
        },
        {
          content: options.cancelText ?? pclText('Common.Action.Cancel'),
          operation: () => close(false),
        },
      ],
    })
    return result.confirmed ? (result.input ?? null) : null
  }

  return {
    isOpen: computed(() => state.value.isOpen),
    options: computed(() => state.value.options),
    inputValue,
    selectedValue,
    open,
    close,
    confirm,
    alert,
    prompt,
  }
}
