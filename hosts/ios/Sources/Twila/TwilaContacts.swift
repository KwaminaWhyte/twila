import UIKit
// Apps that never pick a contact or add an event leave this code out
// (`twila build` sets these from what the app calls, ADR-036).
#if !TWILA_NO_CONTACT_PICKER
import Contacts
import ContactsUI
#endif
#if !TWILA_NO_CALENDAR
import EventKitUI
#endif
#if !TWILA_NO_CALENDAR || !TWILA_NO_CALENDAR_READING
import EventKit
#endif

/// `Calendar.events` reads with the `.calendar` permission (ADR-058);
/// `Contacts.pick` and `Calendar.add` (core.twl, ADR-036) are the system's own
/// contact picker and new-event editor. Both run outside the app, so it
/// needs no permission to read contacts or the calendar.
enum Pickers {
    static func register() {
        TwilaBridge.register("contacts", "pick") { _, reply in
            #if TWILA_NO_CONTACT_PICKER
            NSLog("Twila: this build has no contact picker")
            return .now(nil)
            #else
            ContactPick.show(reply)
            return .later
            #endif
        }
        TwilaBridge.register("calendar", "add") { args, reply in
            #if TWILA_NO_CALENDAR
            NSLog("Twila: this build has no calendar editor")
            return .now(false)
            #else
            EventAdd.show(args, reply)
            return .later
            #endif
        }
        TwilaBridge.register("calendar", "events") { args, reply in
            #if TWILA_NO_CALENDAR_READING
            NSLog("Twila: this build can't read the calendar: add `calendar = \"...\"` to [permissions] in twila.toml")
            return .now([Any]())
            #else
            Permissions.ask("calendar") { ok in
                guard ok else { return DispatchQueue.main.async { reply([Any]()) } }
                DispatchQueue.global(qos: .userInitiated).async {
                    let found = CalendarReader.events(args)
                    DispatchQueue.main.async { reply(found) }
                }
            }
            return .later
            #endif
        }
    }

    /// Where a sheet goes: over whatever shows.
    static func top() -> UIViewController? {
        guard var top = TwilaBridge.controller else { return nil }
        while let p = top.presentedViewController { top = p }
        return top
    }
}

#if !TWILA_NO_CONTACT_PICKER
/// The picker shows people with a phone number; one with several shows
/// them, and the person taps one.
final class ContactPick: NSObject, CNContactPickerDelegate {
    nonisolated(unsafe) static var showing: ContactPick?
    let reply: (Any?) -> Void

    init(_ reply: @escaping (Any?) -> Void) { self.reply = reply }

    static func show(_ reply: @escaping (Any?) -> Void) {
        guard let from = Pickers.top() else { return reply(nil) }
        showing?.reply(nil)
        let p = ContactPick(reply)
        showing = p
        let picker = CNContactPickerViewController()
        picker.delegate = p
        picker.displayedPropertyKeys = [CNContactPhoneNumbersKey]
        picker.predicateForEnablingContact = NSPredicate(format: "phoneNumbers.@count > 0")
        picker.predicateForSelectionOfContact = NSPredicate(format: "phoneNumbers.@count == 1")
        from.present(picker, animated: true)
    }

    func contactPicker(_ picker: CNContactPickerViewController, didSelect contact: CNContact) {
        done(contact, contact.phoneNumbers.first?.value.stringValue)
    }

    func contactPicker(_ picker: CNContactPickerViewController, didSelect property: CNContactProperty) {
        done(property.contact, (property.value as? CNPhoneNumber)?.stringValue)
    }

    func contactPickerDidCancel(_ picker: CNContactPickerViewController) {
        ContactPick.showing = nil
        reply(nil)
    }

    private func done(_ contact: CNContact, _ phone: String?) {
        ContactPick.showing = nil
        let name = CNContactFormatter.string(from: contact, style: .fullName) ?? ""
        reply(["name": name, "phone": phone ?? ""])
    }
}
#endif

#if !TWILA_NO_CALENDAR_READING
/// What `Calendar.events` reads, and the permission for it.
enum CalendarReader {
    nonisolated(unsafe) static let store = EKEventStore()

    static func events(_ args: [String: Any]) -> [[String: Any]] {
        let iso = ISO8601DateFormatter()
        guard let from = (args["from"] as? String).flatMap(iso.date(from:)),
              let to = (args["to"] as? String).flatMap(iso.date(from:)), to > from else { return [] }
        store.refreshSourcesIfNecessary()
        // EventKit looks at four years at most.
        let end = min(to, from.addingTimeInterval(4 * 365 * 86_400))
        return store.events(matching: store.predicateForEvents(withStart: from, end: end, calendars: nil))
            .sorted { $0.startDate < $1.startDate }
            .map { e in
                var out: [String: Any] = [
                    // Every time a repeating event happens has the same
                    // identifier: its start tells them apart.
                    "id": "\(e.eventIdentifier ?? "")@\(Int(e.startDate.timeIntervalSince1970))",
                    "title": e.title ?? "", "starts": iso.string(from: e.startDate), "ends": iso.string(from: e.endDate),
                    "allDay": e.isAllDay, "repeats": e.hasRecurrenceRules, "calendar": e.calendar?.title ?? "",
                ]
                if let l = e.location, !l.isEmpty { out["place"] = l }
                if let n = e.notes, !n.isEmpty { out["notes"] = n }
                return out
            }
    }

    static func status() -> PermissionStatus {
        let s = EKEventStore.authorizationStatus(for: .event)
        if #available(iOS 17, *), s == .fullAccess { return .granted }
        return switch s {
        case .authorized: .granted
        case .notDetermined: .notAsked
        case .restricted: .restricted
        default: .denied
        }
    }

    static func ask(_ done: @escaping (Bool) -> Void) {
        if #available(iOS 17, *) {
            store.requestFullAccessToEvents { ok, _ in done(ok) }
        } else {
            store.requestAccess(to: .event) { ok, _ in done(ok) }
        }
    }
}
#endif

#if !TWILA_NO_CALENDAR
/// The new-event editor, filled in. From iOS 17 it runs outside the app:
/// no calendar permission, and the person picks the calendar.
final class EventAdd: NSObject, EKEventEditViewDelegate {
    nonisolated(unsafe) static var showing: EventAdd?
    static let store = EKEventStore()
    let reply: (Any?) -> Void

    init(_ reply: @escaping (Any?) -> Void) { self.reply = reply }

    static func show(_ args: [String: Any], _ reply: @escaping (Any?) -> Void) {
        guard let from = Pickers.top() else { return reply(false) }
        let iso = ISO8601DateFormatter()
        let starts = (args["starts"] as? String).flatMap(iso.date(from:)) ?? Date()
        let allDay = args["allDay"] as? Bool ?? false
        let ends = (args["ends"] as? String).flatMap(iso.date(from:))
            ?? starts.addingTimeInterval(allDay ? 86_400 : 3_600)
        let event = EKEvent(eventStore: store)
        event.title = args["title"] as? String ?? ""
        event.startDate = starts
        event.endDate = max(ends, starts)
        event.isAllDay = allDay
        event.notes = args["notes"] as? String
        showing?.reply(false)
        let d = EventAdd(reply)
        showing = d
        let editor = EKEventEditViewController()
        editor.eventStore = store
        editor.event = event
        editor.editViewDelegate = d
        from.present(editor, animated: true)
    }

    func eventEditViewController(_ c: EKEventEditViewController, didCompleteWith action: EKEventEditViewAction) {
        c.dismiss(animated: true)
        EventAdd.showing = nil
        reply(action == .saved)
    }
}
#endif
