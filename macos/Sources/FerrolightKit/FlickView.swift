import AppKit
import QuartzCore

/// How Flick stands for a Tip's sign (ADR 0013): asleep for the Commands Tip,
/// which has no sign, beaming with its star, and otherwise awake, holding the
/// sign up in its raised right hand.
struct FlickPose: Equatable {
    let face: FlickDrawing.Face
    let arm: FlickDrawing.Arm
    let sign: FlickDrawing.Sign?

    init(face: FlickDrawing.Face, arm: FlickDrawing.Arm, sign: FlickDrawing.Sign?) {
        self.face = face
        self.arm = arm
        self.sign = sign
    }

    init(for sign: Tip.Sign) {
        switch sign {
        case .none: self.init(face: .asleep, arm: .rest, sign: nil)
        case .star: self.init(face: .beaming, arm: .raised, sign: .star)
        case .slash: self.init(face: .awake, arm: .raised, sign: .slash)
        case .equals: self.init(face: .awake, arm: .raised, sign: .equals)
        case .percent: self.init(face: .awake, arm: .raised, sign: .percent)
        case .coin: self.init(face: .awake, arm: .raised, sign: .coin)
        case .clock: self.init(face: .awake, arm: .raised, sign: .clock)
        case .initials: self.init(face: .awake, arm: .raised, sign: .initials)
        case .menu: self.init(face: .awake, arm: .raised, sign: .menu)
        case .number: self.init(face: .awake, arm: .raised, sign: .number)
        case .clipboard: self.init(face: .awake, arm: .raised, sign: .clipboard)
        case .tab: self.init(face: .awake, arm: .raised, sign: .tab)
        case .eye: self.init(face: .awake, arm: .raised, sign: .eye)
        case .keyword: self.init(face: .awake, arm: .raised, sign: .keyword)
        case .hotkey: self.init(face: .awake, arm: .raised, sign: .hotkey)
        case .snippet: self.init(face: .awake, arm: .raised, sign: .snippet)
        case .window: self.init(face: .awake, arm: .raised, sign: .window)
        }
    }

    var parts: [FlickDrawing.Part] {
        FlickDrawing.parts(face: face, arm: arm, sign: sign)
    }
}

/// ADR 0013's motion as Core Animation plays it, in Flick's 200 × 200 box,
/// y down. Each animation repeats for ever and runs in the render server, so
/// the app itself does nothing while Flick moves.
enum FlickMotion {
    typealias M = FlickDrawing.Motion

    /// Breathing: the whole of Flick but its shadow rises and settles.
    static func breathing() -> CAAnimation {
        let rise = CABasicAnimation(keyPath: "transform.translation.y")
        rise.fromValue = 0
        rise.toValue = -M.breathingRise
        rise.duration = M.breathingPeriod / 2
        rise.autoreverses = true
        rise.repeatCount = .infinity
        rise.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
        return rise
    }

    /// The flicker: the flame stretches upward, narrows and leans a little
    /// right, about the middle of its base, and back.
    static func flicker() -> CAAnimation {
        let stretch = CABasicAnimation(keyPath: "transform")
        stretch.fromValue = CATransform3DIdentity
        stretch.toValue = flickerTransform
        stretch.duration = M.flickerPeriod / 2
        stretch.autoreverses = true
        stretch.repeatCount = .infinity
        stretch.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
        return stretch
    }

    /// The flame at its tallest: narrower, taller, its tip leaning right. y is
    /// down, so a point above the base, at a negative y from it, moves right.
    static var flickerTransform: CATransform3D {
        var transform = CATransform3DMakeScale(M.flickerScaleX, M.flickerScaleY, 1)
        transform.m21 = -tan(M.flickerSkewDegrees * .pi / 180)
        return transform
    }

    /// The blink: both eyes close about their centre line and open again,
    /// once in each period.
    static func blink() -> CAAnimation {
        let blink = CAKeyframeAnimation(keyPath: "transform.scale.y")
        // Doubles throughout: a literal mixing 1 and 0.1 is stored as Ints and a
        // Double, and an Int read back from `values` is not a Double.
        blink.values = [1, 1, M.blinkScaleY, 1] as [Double]
        blink.keyTimes = [0, M.blinkStart, M.blinkClosed, 1].map { NSNumber(value: $0) }
        blink.duration = M.blinkPeriod
        blink.repeatCount = .infinity
        return blink
    }

    /// The clock's hand turns once in each period, clockwise as seen: the box
    /// is drawn mirrored, y down, so a turn that would be anticlockwise is.
    static func clockHand() -> CAAnimation {
        let turn = CABasicAnimation(keyPath: "transform.rotation.z")
        turn.fromValue = 0
        turn.toValue = 2 * Double.pi
        turn.duration = M.clockHandPeriod
        turn.repeatCount = .infinity
        return turn
    }

    /// A z drifts up and right from a little low, unseen, seen from 30% to
    /// 70% of the way, and unseen again at its end. The second z is half a
    /// drift behind the first.
    static func zDrift(behind: Bool) -> CAAnimation {
        let x = CABasicAnimation(keyPath: "transform.translation.x")
        x.fromValue = 0
        x.toValue = M.zDriftX
        let y = CABasicAnimation(keyPath: "transform.translation.y")
        y.fromValue = M.zRiseFromY
        y.toValue = M.zDriftY
        let seen = CAKeyframeAnimation(keyPath: "opacity")
        seen.values = [0, 1, 1, 0]
        seen.keyTimes = [0, 0.3, 0.7, 1]
        let drift = CAAnimationGroup()
        drift.animations = [x, y, seen]
        drift.duration = M.zPeriod
        drift.repeatCount = .infinity
        drift.timeOffset = behind ? M.zPeriod / 2 : 0
        return drift
    }

    /// When a Tip changes, the moment the old sign is down and the new one
    /// starts up, in seconds: at once from a pose with no sign.
    static func swapTime(from old: FlickPose) -> Double {
        old.sign == nil ? 0 : M.signLower
    }

    /// How far the arm turns to lower its sign, in radians: clockwise as seen,
    /// as the box is drawn mirrored.
    static var lowered: Double { M.signLowerDegrees * .pi / 180 }

    /// The old arm and sign going down: the arm turns about the shoulder,
    /// speeding up, while the sign fades. The layer is kept seen only while
    /// this runs.
    static func lowerSign() -> CAAnimation {
        let turn = CABasicAnimation(keyPath: "transform.rotation.z")
        turn.fromValue = 0
        turn.toValue = lowered
        turn.timingFunction = CAMediaTimingFunction(controlPoints: 0.4, 0, 1, 1)
        let seen = CABasicAnimation(keyPath: "opacity")
        seen.fromValue = 1
        seen.toValue = 1
        let group = CAAnimationGroup()
        group.animations = [turn, seen]
        group.duration = M.signLower
        return group
    }

    /// The sign fading as its arm goes down.
    static func signFadesOut() -> CAAnimation {
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = 1
        fade.toValue = 0
        fade.duration = signFadeOut
        fade.fillMode = .forwards
        fade.isRemovedOnCompletion = false
        return fade
    }

    /// The new arm coming up with its sign, from down by the side, once the
    /// old one is down at `swap`, overshooting a little. Unseen until then.
    static func raiseSign(at swap: Double) -> CAAnimation {
        let total = swap + M.signRaise
        let turn = CAKeyframeAnimation(keyPath: "transform.rotation.z")
        turn.values = [lowered, lowered, 0]
        turn.keyTimes = [0, swap / total, 1].map { NSNumber(value: $0) }
        turn.timingFunctions = [
            CAMediaTimingFunction(name: .linear), CAMediaTimingFunction(controlPoints: 0.34, 1.45, 0.64, 1),
        ]
        let group = CAAnimationGroup()
        group.animations = [turn, appears(at: swap, of: total)]
        group.duration = total
        return group
    }

    /// The new sign fading in as its arm comes up.
    static func signFadesIn(at swap: Double) -> CAAnimation {
        fade(from: 0, to: 1, start: swap + signFadeInDelay, length: signFadeIn)
    }

    /// The new arm at rest, for the sleeping Tip: unseen until the old one is down.
    static func armAppears(at swap: Double) -> CAAnimation {
        let shown = appears(at: swap, of: swap)
        shown.duration = swap
        return shown
    }

    /// The old face fading out as the old sign goes down, and the new one in
    /// as the new sign comes up: at once from a pose with no sign.
    static func faceFadesOut(at swap: Double) -> CAAnimation {
        fade(from: 1, to: 0, start: max(0, swap - M.wordsFade), length: M.wordsFade)
    }

    static func faceFadesIn(at swap: Double) -> CAAnimation {
        fade(from: 0, to: 1, start: swap, length: M.wordsFade)
    }

    /// Opacity from `from` to `to` over `length` seconds from `start`, held
    /// at `from` before: the layer's own opacity is what it ends at.
    static func fade(from: Double, to: Double, start: Double, length: Double) -> CAAnimation {
        let fade = CAKeyframeAnimation(keyPath: "opacity")
        let total = start + length
        fade.values = [from, from, to] as [Double]
        fade.keyTimes = [0, start / total, 1].map { NSNumber(value: $0) }
        fade.duration = total
        return fade
    }

    /// Opacity 0 until `swap`, then 1, over `total` seconds.
    private static func appears(at swap: Double, of total: Double) -> CAKeyframeAnimation {
        let shown = CAKeyframeAnimation(keyPath: "opacity")
        shown.values = [0, 1] as [Double]
        shown.keyTimes = [0, swap / max(total, 0.0001)].map { NSNumber(value: $0) }
        shown.calculationMode = .discrete
        return shown
    }

    /// The sign fades out a little faster than its arm goes down, and in a
    /// little after its arm starts up.
    static let signFadeOut = 0.14
    static let signFadeInDelay = 0.08
    static let signFadeIn = 0.22

    /// Where the pupils turn, from rest, to look at `pointer` in Flick's box:
    /// towards it, by up to `FlickDrawing.pupilTravel`, less when it is near
    /// the eyes. Ahead, at rest, with no pointer.
    static func pupilOffset(lookingAt pointer: CGPoint?) -> CGVector {
        guard let pointer else { return CGVector(dx: 0, dy: 0) }
        let rest = FlickDrawing.pupilsRest
        let eyes = CGPoint(x: (rest[0].x + rest[1].x) / 2, y: (rest[0].y + rest[1].y) / 2)
        let dx = pointer.x - eyes.x
        let dy = pointer.y - eyes.y
        let distance = (dx * dx + dy * dy).squareRoot()
        guard distance > 0 else { return CGVector(dx: 0, dy: 0) }
        // Full travel from this far off; nearer, the pupils turn less.
        let reach: CGFloat = 60
        let travel = FlickDrawing.pupilTravel * min(1, distance / reach)
        return CGVector(dx: dx / distance * travel, dy: dy / distance * travel)
    }
}

/// Flick, drawn as layers of Core Animation, one for each part that moves, so
/// that each moves alone (ADR 0013). It moves only while `isMoving`: the Tip
/// sets that only while it is on the screen and Reduce Motion is off. Its
/// pupils look at a point given to `look(at:)`, and ahead without one. Given
/// a new pose by `change(to:)`, it lowers its sign and raises the new one.
///
/// It draws itself too, in `draw(_:)`, so that the screenshots, drawn
/// offscreen, show it.
final class FlickView: NSView {
    /// The pose shown; changing it lays out Flick's parts again.
    var pose = FlickPose(for: .slash) {
        didSet {
            if pose != oldValue, !isChanging { build() }
        }
    }

    /// Whether Flick breathes, flickers, blinks and moves its sign.
    var isMoving = false {
        didSet {
            if isMoving != oldValue { animate() }
        }
    }

    /// The box Flick is drawn in, 200 × 200, mirrored so that y is down as in
    /// the drawing, and scaled to the view.
    private let canvas = CALayer()
    /// Everything but the shadow: what breathes.
    private let figure = CALayer()
    /// The parts by name, each a layer of its own.
    private var layers: [String: CALayer] = [:]
    /// The eyes' layer, which blinks, holding the pupils' layer.
    private var eyes: CALayer?
    /// The face's parts, which change with the pose.
    private(set) var face = CALayer()
    /// The right arm and the sign in its hand, which turn together about the
    /// shoulder to lower the sign and raise the next.
    private(set) var arm = CALayer()
    /// The sign's card and its parts, in `arm`; nil with no sign.
    private(set) var sign: CALayer?
    /// The old arm and face while they go, after `change(to:)`.
    private(set) var leaving: [CALayer] = []
    /// Set while `change(to:)` sets the pose, which it lays out itself.
    private var isChanging = false
    /// Where the pupils look, from rest, in the box.
    private(set) var pupilOffset = CGVector(dx: 0, dy: 0)

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        // Layer-hosting: these layers are Flick's own.
        let root = CALayer()
        root.isGeometryFlipped = false
        layer = root
        wantsLayer = true
        root.addSublayer(canvas)
        setAccessibilityElement(false)
        build()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("FlickView is not loaded from a nib")
    }

    override var isOpaque: Bool { false }

    // Flick takes no clicks.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    /// How many points of the view one unit of the box takes.
    var scale: CGFloat {
        min(bounds.width, bounds.height) / 200
    }

    /// The point in the box under `point`, in the view's coordinates.
    func boxPoint(_ point: CGPoint) -> CGPoint {
        let side = 200 * scale
        let left = bounds.midX - side / 2
        let top = bounds.midY + side / 2
        return CGPoint(x: (point.x - left) / max(scale, 0.0001), y: (top - point.y) / max(scale, 0.0001))
    }

    /// Turns the pupils to `point`, in the view's coordinates, or ahead when nil.
    func look(at point: CGPoint?) {
        let offset = FlickMotion.pupilOffset(lookingAt: point.map(boxPoint))
        guard offset != pupilOffset else { return }
        pupilOffset = offset
        CATransaction.begin()
        CATransaction.setAnimationDuration(0.15)
        layers["pupils"]?.transform = CATransform3DMakeTranslation(offset.dx, offset.dy, 0)
        CATransaction.commit()
    }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        canvas.bounds = CGRect(x: 0, y: 0, width: 200, height: 200)
        canvas.position = CGPoint(x: bounds.midX, y: bounds.midY)
        canvas.transform = CATransform3DMakeScale(scale, -scale, 1)
        updateContentsScale()
        CATransaction.commit()
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        updateContentsScale()
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        updateContentsScale()
        animate()
    }

    /// Each part's bitmap is drawn at the pixels it takes on the screen.
    private func updateContentsScale() {
        let pixels = (window?.backingScaleFactor ?? 2) * max(scale, 0.1)
        for layer in layers.values where layer.contentsScale != pixels {
            layer.contentsScale = pixels
            layer.setNeedsDisplay()
        }
    }

    /// Lays out the pose's parts as layers, back to front: what never
    /// changes, then the face, then the arm with its sign.
    private func build() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        canvas.sublayers = nil
        figure.sublayers = nil
        layers = [:]
        leaving = []
        figure.removeAllAnimations()
        figure.bounds = CGRect(x: 0, y: 0, width: 200, height: 200)
        figure.position = CGPoint(x: 100, y: 100)
        let changing = Set(Self.faceNames + Self.armNames)
        for part in pose.parts where !changing.contains(part.name) {
            let layer = FlickPartLayer(part)
            layers[part.name] = layer
            switch part.name {
            case "shadow":
                canvas.addSublayer(layer)
            case "body", "highlight":
                Self.anchor(layer, at: FlickDrawing.flickerAnchor)
                figure.addSublayer(layer)
            default:
                figure.addSublayer(layer)
            }
        }
        canvas.addSublayer(figure)
        face = makeFace()
        figure.addSublayer(face)
        arm = makeArm()
        figure.addSublayer(arm)
        CATransaction.commit()
        updateContentsScale()
        animate()
    }

    /// Every part a face may have, and every part the right arm may hold.
    private static let faceNames = FlickDrawing.Face.allCases.flatMap {
        FlickDrawing.faceParts($0).map(\.name)
    }
    private static let armNames =
        ["armRightRest", "armRightRaised", "signCard"]
        + FlickDrawing.Sign.allCases.flatMap { FlickDrawing.signParts($0).map(\.name) }

    /// The pose's face, as a layer covering the box; the eyes in a layer of
    /// their own, which blinks, holding the pupils and their glints.
    private func makeFace() -> CALayer {
        let face = Self.box()
        let names = Set(Self.faceNames)
        eyes = nil
        for part in pose.parts where names.contains(part.name) {
            let layer = FlickPartLayer(part)
            layers[part.name] = layer
            switch part.name {
            case "eyeLeft", "eyeRight", "pupils", "glints":
                if eyes == nil {
                    let eyes = Self.box()
                    Self.anchor(eyes, at: FlickDrawing.blinkAnchor)
                    face.addSublayer(eyes)
                    self.eyes = eyes
                }
                eyes?.addSublayer(layer)
            default:
                face.addSublayer(layer)
            }
        }
        // The pupils and their glints move together.
        if let pupils = layers["pupils"], let glints = layers["glints"] {
            glints.removeFromSuperlayer()
            pupils.addSublayer(glints)
            glints.position = CGPoint(x: 100, y: 100)
            pupils.transform = CATransform3DMakeTranslation(pupilOffset.dx, pupilOffset.dy, 0)
        }
        return face
    }

    /// The pose's right arm and its sign, as a layer covering the box that
    /// turns about the right shoulder.
    private func makeArm() -> CALayer {
        let arm = Self.box()
        Self.anchor(arm, at: FlickDrawing.waveAnchor)
        let names = Set(Self.armNames)
        sign = nil
        for part in pose.parts where names.contains(part.name) {
            let layer = FlickPartLayer(part)
            layers[part.name] = layer
            if part.name.hasPrefix("armRight") {
                arm.addSublayer(layer)
                continue
            }
            if sign == nil {
                let sign = Self.box()
                arm.addSublayer(sign)
                self.sign = sign
            }
            if part.name == "clockHand" { Self.anchor(layer, at: FlickDrawing.clockHandAnchor) }
            sign?.addSublayer(layer)
        }
        return arm
    }

    /// A layer covering the whole box, in the middle of its parent's box.
    private static func box() -> CALayer {
        let layer = CALayer()
        layer.bounds = CGRect(x: 0, y: 0, width: 200, height: 200)
        layer.position = CGPoint(x: 100, y: 100)
        return layer
    }

    /// Changes to `new` as a Tip changes (ADR 0013): while Flick moves, its
    /// arm lowers the old sign and raises the new one, and a new face fades
    /// in as the old fades out. Flick itself does not fade or move. Still, or
    /// out of a window, it changes at once. The new pose is the layers' own
    /// state at once, so a screenshot shows it; only the motion is left to run.
    func change(to new: FlickPose) {
        guard new != pose else { return }
        guard isMoving, window != nil else {
            pose = new
            return
        }
        let old = pose
        let swap = FlickMotion.swapTime(from: old)
        isChanging = true
        pose = new
        isChanging = false
        let oldArm = arm
        let oldSign = sign
        let oldFace = face
        let faceChanges = new.face != old.face
        // What stays to be seen going: the old arm while it lowers its sign,
        // and the old face while it fades.
        let going = (swap > 0 ? [oldArm] : []) + (faceChanges ? [oldFace] : [])
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        // Set before the animations: it waits only for those added after it.
        CATransaction.setCompletionBlock {
            for layer in going { layer.removeFromSuperlayer() }
        }
        for layer in leaving { layer.removeFromSuperlayer() }
        for name in Self.armNames { layers[name] = nil }
        arm = makeArm()
        figure.insertSublayer(arm, above: oldArm)
        if swap > 0 {
            oldArm.opacity = 0
            oldArm.add(FlickMotion.lowerSign(), forKey: "lower")
            oldSign?.add(FlickMotion.signFadesOut(), forKey: "fade")
        } else {
            oldArm.removeFromSuperlayer()
        }
        if new.sign != nil {
            arm.add(FlickMotion.raiseSign(at: swap), forKey: "raise")
            sign?.add(FlickMotion.signFadesIn(at: swap), forKey: "fade")
        } else if swap > 0 {
            arm.add(FlickMotion.armAppears(at: swap), forKey: "appear")
        }
        if faceChanges {
            for name in Self.faceNames { layers[name] = nil }
            face = makeFace()
            figure.insertSublayer(face, above: oldFace)
            oldFace.opacity = 0
            oldFace.add(FlickMotion.faceFadesOut(at: swap), forKey: "fade")
            face.add(FlickMotion.faceFadesIn(at: swap), forKey: "fade")
        }
        leaving = going
        CATransaction.commit()
        updateContentsScale()
        animateParts()
    }

    /// Places `layer`, which covers the whole box, so that it turns and
    /// scales about `point` in the box.
    private static func anchor(_ layer: CALayer, at point: CGPoint) {
        layer.anchorPoint = CGPoint(x: point.x / 200, y: point.y / 200)
        layer.position = point
    }

    /// The names of the animations on each layer while Flick moves: for the
    /// tests, which cannot see the screen.
    var animationKeys: [String: [String]] {
        var keys: [String: [String]] = [:]
        for (name, layer) in layers {
            if let found = layer.animationKeys(), !found.isEmpty { keys[name] = found }
        }
        if let found = figure.animationKeys(), !found.isEmpty { keys["figure"] = found }
        if let found = eyes?.animationKeys(), !found.isEmpty { keys["eyes"] = found }
        if let found = arm.animationKeys(), !found.isEmpty { keys["arm"] = found }
        if let found = face.animationKeys(), !found.isEmpty { keys["face"] = found }
        if let found = sign?.animationKeys(), !found.isEmpty { keys["sign"] = found }
        return keys
    }

    /// Adds the motion to the layers while Flick moves and is in a window,
    /// and takes it all away otherwise, so that nothing runs while it is not seen.
    private func animate() {
        let all = [figure] + (eyes.map { [$0] } ?? []) + Array(layers.values)
        for layer in all { layer.removeAllAnimations() }
        for layer in [arm, face] + (sign.map { [$0] } ?? []) { layer.removeAllAnimations() }
        guard isMoving, window != nil else { return }
        figure.add(FlickMotion.breathing(), forKey: "breathing")
        animateParts()
    }

    /// The motion of each part but the breathing. A part already moving is
    /// left as it is, so a change of pose does not start it again.
    private func animateParts() {
        guard isMoving, window != nil else { return }
        func add(_ animation: @autoclosure () -> CAAnimation, to layer: CALayer?, as key: String) {
            if let layer, layer.animation(forKey: key) == nil { layer.add(animation(), forKey: key) }
        }
        for name in ["body", "highlight"] {
            add(FlickMotion.flicker(), to: layers[name], as: "flicker")
        }
        if pose.face == .awake { add(FlickMotion.blink(), to: eyes, as: "blink") }
        add(FlickMotion.clockHand(), to: layers["clockHand"], as: "turn")
        add(FlickMotion.zDrift(behind: false), to: layers["zLarge"], as: "drift")
        add(FlickMotion.zDrift(behind: true), to: layers["zSmall"], as: "drift")
    }

    /// Draws Flick as its layers stand, still, for the screenshots.
    override func draw(_ dirtyRect: NSRect) {
        guard let context = NSGraphicsContext.current?.cgContext, let layer else { return }
        for part in layers.values { part.displayIfNeeded() }
        layer.render(in: context)
    }
}

/// One of Flick's parts as a layer covering the whole box, drawn once into
/// its own bitmap and then only moved.
final class FlickPartLayer: CALayer {
    let part: FlickDrawing.Part

    init(_ part: FlickDrawing.Part) {
        self.part = part
        super.init()
        bounds = CGRect(x: 0, y: 0, width: 200, height: 200)
        position = CGPoint(x: 100, y: 100)
        needsDisplayOnBoundsChange = true
        setNeedsDisplay()
    }

    // Core Animation copies a layer to show it moving.
    override init(layer: Any) {
        part = (layer as! FlickPartLayer).part
        super.init(layer: layer)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("FlickPartLayer is not loaded from a nib")
    }

    override func draw(in context: CGContext) {
        FlickPainter.paint(part, in: context)
    }
}

/// Paints Flick's parts into a context whose coordinates are the box's.
enum FlickPainter {
    static func color(_ rgb: UInt32) -> CGColor {
        CGColor(
            srgbRed: CGFloat((rgb >> 16) & 0xFF) / 255, green: CGFloat((rgb >> 8) & 0xFF) / 255,
            blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
    }

    static let ember: UInt32 = 0xD9481F
    static let molten: UInt32 = 0xF5A524

    static func paint(_ part: FlickDrawing.Part, in context: CGContext) {
        context.saveGState()
        defer { context.restoreGState() }
        context.setAlpha(part.opacity)
        context.setLineCap(.round)
        context.setLineJoin(.round)
        switch part.paint {
        case .fill(let rgb):
            context.addPath(part.path)
            context.setFillColor(color(rgb))
            context.fillPath()
        case .flame:
            let box = part.path.boundingBoxOfPath
            gradient(
                part.path, in: context, from: CGPoint(x: box.midX, y: box.minY),
                to: CGPoint(x: box.midX, y: box.maxY), colors: [molten, ember])
        case .heat:
            let box = part.path.boundingBoxOfPath
            gradient(
                part.path, in: context, from: CGPoint(x: box.minX, y: box.minY),
                to: CGPoint(x: box.maxX, y: box.maxY), colors: [ember, molten])
        case .stroke(let rgb, let width):
            context.addPath(part.path)
            context.setStrokeColor(color(rgb))
            context.setLineWidth(width)
            context.strokePath()
        case .filledAndStroked(let fill, let stroke, let width):
            context.addPath(part.path)
            context.setFillColor(color(fill))
            context.setStrokeColor(color(stroke))
            context.setLineWidth(width)
            context.drawPath(using: .fillStroke)
        }
    }

    private static func gradient(
        _ path: CGPath, in context: CGContext, from start: CGPoint, to end: CGPoint,
        colors: [UInt32]
    ) {
        guard
            let gradient = CGGradient(
                colorsSpace: CGColorSpace(name: CGColorSpace.sRGB),
                colors: colors.map(color) as CFArray, locations: [0, 1])
        else { return }
        context.addPath(path)
        context.clip()
        context.drawLinearGradient(
            gradient, start: start, end: end,
            options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    }
}
