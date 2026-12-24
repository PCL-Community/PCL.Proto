import type { ButtonType } from '@/components/widget/PButton.vue'
import { type Ref } from 'vue'

export interface ModalButtonOption {
  type?: ButtonType
  content: string
  operation?: () => any | Promise<any>
}

export interface ModalSelectOption {
  value: string
  label: string
  icon?: string
}

export interface ModalResult {
  confirmed: boolean
  input?: string
  selected?: string
}

export enum ModalWidthVariant {
  Slim = 400,
  Fat = 560,
}

export interface ModalOptions {
  content?: string
  title?: string
  width?: ModalWidthVariant
  buttons?: ModalButtonOption[]
  showInput?: boolean
  defaultInputText?: string
  selectOptions?: ModalSelectOption[]
  confirmText?: string
  cancelText?: string
}

export interface ModalConfirmOptions {
  title?: string
  content: string
  confirmText?: string
  cancelText?: string
  confirmType?: ButtonType
  width?: ModalWidthVariant
}

export interface ModalAlertOptions {
  title?: string
  content: string
  confirmText?: string
  width?: ModalWidthVariant
}

export interface ModalPromptOptions {
  title: string
  content?: string
  defaultInputText?: string
  confirmText?: string
  cancelText?: string
  width?: ModalWidthVariant
  validate?: (value: string | undefined) => boolean
}

export interface ModalApi {
  isOpen: Ref<boolean>
  options: Ref<ModalOptions>
  inputValue: Ref<string | undefined>
  selectedValue: Ref<string | undefined>
  open: (options: ModalOptions) => Promise<ModalResult>
  close: (result?: boolean) => void
  confirm: (options: ModalConfirmOptions) => Promise<boolean>
  alert: (options: ModalAlertOptions) => Promise<void>
  prompt: (options: ModalPromptOptions) => Promise<string | null>
}
