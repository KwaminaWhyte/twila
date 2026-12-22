import { useRef, useState } from 'react';
import {
  AccessibilityInfo,
  KeyboardAvoidingView,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  type TextInputInstance,
  View,
} from 'react-native';

const EMAIL_ERROR = 'Enter a valid email';
const MESSAGE_ERROR = 'Write a message';
const SENT_MESSAGE = 'Message sent';

export default function ContactUs() {
  const [email, setEmail] = useState('');
  const [message, setMessage] = useState('');
  const [emailError, setEmailError] = useState<string | null>(null);
  const [messageError, setMessageError] = useState<string | null>(null);
  const [sent, setSent] = useState(false);

  const emailRef = useRef<TextInputInstance>(null);
  const messageRef = useRef<TextInputInstance>(null);

  const handleSend = () => {
    const trimmedEmail = email.trim();
    const hasEmailError = !trimmedEmail.includes('@');
    const hasMessageError = message.trim().length === 0;

    setEmailError(hasEmailError ? EMAIL_ERROR : null);
    setMessageError(hasMessageError ? MESSAGE_ERROR : null);
    setSent(false);

    if (hasEmailError) {
      // Move focus to the first invalid field so the screen reader announces its error.
      emailRef.current?.focus();
      return;
    }
    if (hasMessageError) {
      messageRef.current?.focus();
      return;
    }

    setSent(true);
    AccessibilityInfo.announceForAccessibility(SENT_MESSAGE);
  };

  return (
    <KeyboardAvoidingView
      style={styles.flex}
      behavior={Platform.OS === 'ios' ? 'padding' : undefined}
    >
      <ScrollView
        style={styles.flex}
        contentContainerStyle={styles.content}
        keyboardShouldPersistTaps="handled"
      >
        <View style={styles.field}>
          {/* The input's accessibilityLabel carries the name, so the visible label is hidden from screen readers to avoid reading it twice. */}
          <Text
            style={styles.label}
            accessibilityElementsHidden
            importantForAccessibility="no-hide-descendants"
          >
            Your email
          </Text>
          <TextInput
            ref={emailRef}
            style={[styles.input, emailError ? styles.inputInvalid : null]}
            value={email}
            onChangeText={(text) => {
              setEmail(text);
              if (emailError) setEmailError(null);
            }}
            keyboardType="email-address"
            autoCapitalize="none"
            autoCorrect={false}
            autoComplete="email"
            textContentType="emailAddress"
            returnKeyType="next"
            onSubmitEditing={() => messageRef.current?.focus()}
            accessibilityLabel="Your email"
            // No native aria-errormessage in this React Native version, so the error is
            // attached to the field as its hint, which is read right after the label.
            accessibilityHint={emailError ?? undefined}
          />
          {emailError ? (
            <Text
              style={styles.error}
              accessibilityElementsHidden
              importantForAccessibility="no-hide-descendants"
            >
              {emailError}
            </Text>
          ) : null}
        </View>

        <View style={styles.field}>
          <Text
            style={styles.label}
            accessibilityElementsHidden
            importantForAccessibility="no-hide-descendants"
          >
            Message
          </Text>
          <TextInput
            ref={messageRef}
            style={[styles.input, styles.multiline, messageError ? styles.inputInvalid : null]}
            value={message}
            onChangeText={(text) => {
              setMessage(text);
              if (messageError) setMessageError(null);
            }}
            multiline
            textAlignVertical="top"
            accessibilityLabel="Message"
            accessibilityHint={messageError ?? undefined}
          />
          {messageError ? (
            <Text
              style={styles.error}
              accessibilityElementsHidden
              importantForAccessibility="no-hide-descendants"
            >
              {messageError}
            </Text>
          ) : null}
        </View>

        <Pressable
          onPress={handleSend}
          accessibilityRole="button"
          accessibilityLabel="Send"
          accessibilityHint="Sends your message to our support team"
          style={({ pressed }) => [styles.button, pressed ? styles.buttonPressed : null]}
        >
          <Text style={styles.buttonText}>Send</Text>
        </Pressable>

        {sent ? <Text style={styles.success}>{SENT_MESSAGE}</Text> : null}
      </ScrollView>
    </KeyboardAvoidingView>
  );
}

const styles = StyleSheet.create({
  flex: {
    flex: 1,
    backgroundColor: '#fff',
  },
  content: {
    padding: 20,
    gap: 20,
  },
  field: {
    gap: 6,
  },
  label: {
    fontSize: 16,
    fontWeight: '600',
    color: '#111',
  },
  input: {
    borderWidth: 1,
    borderColor: '#888',
    borderRadius: 8,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontSize: 16,
    color: '#111',
  },
  inputInvalid: {
    borderColor: '#b00020',
    borderWidth: 2,
  },
  multiline: {
    minHeight: 140,
  },
  error: {
    color: '#b00020',
    fontSize: 14,
  },
  button: {
    backgroundColor: '#1456d9',
    borderRadius: 8,
    paddingVertical: 14,
    alignItems: 'center',
  },
  buttonPressed: {
    opacity: 0.8,
  },
  buttonText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '600',
  },
  success: {
    color: '#1b5e20',
    fontSize: 16,
    fontWeight: '600',
  },
});
