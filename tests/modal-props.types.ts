import type { ModalProps } from '../packages/ui/src';

type Equal<Left, Right> =
  (<Value>() => Value extends Left ? 1 : 2) extends
  (<Value>() => Value extends Right ? 1 : 2)
    ? true
    : false;
type Expect<Value extends true> = Value;

type SupportedModalSize =
  | 'sm'
  | 'md'
  | 'lg'
  | 'xl'
  | '2xl'
  | '3xl'
  | '4xl'
  | 'full';

type ModalSizeContract = Expect<
  Equal<ModalProps['size'], SupportedModalSize | undefined>
>;

declare const modalProps: Omit<ModalProps, 'size'>;

const supportedModalProps: ModalProps[] = [
  { ...modalProps, size: 'sm' },
  { ...modalProps, size: 'md' },
  { ...modalProps, size: 'lg' },
  { ...modalProps, size: 'xl' },
  { ...modalProps, size: '2xl' },
  { ...modalProps, size: '3xl' },
  { ...modalProps, size: '4xl' },
  { ...modalProps, size: 'full' },
  { ...modalProps },
];

const unsupportedModalProps: ModalProps = {
  ...modalProps,
  // @ts-expect-error Unsupported modal sizes must fail type checking.
  size: 'large',
};

void (null as unknown as ModalSizeContract);
void supportedModalProps;
void unsupportedModalProps;
