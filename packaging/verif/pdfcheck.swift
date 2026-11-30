// Contrôle indépendant d'un PDF exporté par StoryCraft (PDFKit et CoreGraphics, sans code du projet).
//
//   swift pdfcheck.swift fichier.pdf sortie.png [apercu1.png apercu2.png …]
//   options : --attendu "texte"   (répétable) le texte doit être extrait tel quel
//
// Affiche pages, format, polices, opérateurs et texte ; rend chaque page en PNG (144 ppp). Si des aperçus
// sont fournis (un par page), compare chaque page au pixel près. Code de sortie 1 en cas d'échec.

import AppKit
import CoreGraphics
import Foundation
import PDFKit

var files: [String] = []
var expected: [String] = []
var it = CommandLine.arguments.dropFirst().makeIterator()
while let a = it.next() {
    if a == "--attendu" { if let t = it.next() { expected.append(t) } } else { files.append(a) }
}
guard files.count >= 2, let kit = PDFDocument(url: URL(fileURLWithPath: files[0])),
      let doc = CGPDFDocument(URL(fileURLWithPath: files[0]) as CFURL) else {
    print("usage : swift pdfcheck.swift fichier.pdf sortie.png [apercus…]"); exit(2)
}
let previews = Array(files.dropFirst(2))
var failures: [String] = []

// --- Polices --------------------------------------------------------------------------------------

struct FontInfo: Hashable { var name: String; var embedded: Bool; var unicode: Bool }
func fonts(of page: CGPDFPage) -> Set<FontInfo> {
    var out = Set<FontInfo>()
    var res: CGPDFDictionaryRef?
    guard let d = page.dictionary, CGPDFDictionaryGetDictionary(d, "Resources", &res), let res else { return out }
    var fd: CGPDFDictionaryRef?
    guard CGPDFDictionaryGetDictionary(res, "Font", &fd), let fd else { return out }
    CGPDFDictionaryApplyBlock(fd, { _, obj, _ in
        var f: CGPDFDictionaryRef?
        guard CGPDFObjectGetValue(obj, .dictionary, &f), let f else { return true }
        var n: UnsafePointer<CChar>?
        CGPDFDictionaryGetName(f, "BaseFont", &n)
        var tu: CGPDFStreamRef?
        let uni = CGPDFDictionaryGetStream(f, "ToUnicode", &tu)
        var desc = f
        var kids: CGPDFArrayRef?
        var kid: CGPDFDictionaryRef?
        if CGPDFDictionaryGetArray(f, "DescendantFonts", &kids), let kids, CGPDFArrayGetDictionary(kids, 0, &kid), let kid { desc = kid }
        var fdesc: CGPDFDictionaryRef?
        var emb = false
        if CGPDFDictionaryGetDictionary(desc, "FontDescriptor", &fdesc), let fdesc {
            var s: CGPDFStreamRef?
            for key in ["FontFile", "FontFile2", "FontFile3"] where CGPDFDictionaryGetStream(fdesc, key, &s) { emb = true }
        }
        out.insert(FontInfo(name: n.map { String(cString: $0) } ?? "?", embedded: emb, unicode: uni))
        return true
    }, nil)
    return out
}

// --- Opérateurs -----------------------------------------------------------------------------------

final class Count { var path = 0, text = 0, image = 0, clip = 0 }
let table = CGPDFOperatorTableCreate()!
func operators(of page: CGPDFPage) -> Count {
    let c = Count()
    func add(_ op: String, _ cb: @escaping CGPDFOperatorCallback) { CGPDFOperatorTableSetCallback(table, op, cb) }
    for op in ["m", "l", "c", "re"] { add(op) { _, i in Unmanaged<Count>.fromOpaque(i!).takeUnretainedValue().path += 1 } }
    for op in ["Tj", "TJ", "'", "\""] { add(op) { _, i in Unmanaged<Count>.fromOpaque(i!).takeUnretainedValue().text += 1 } }
    for op in ["W", "W*"] { add(op) { _, i in Unmanaged<Count>.fromOpaque(i!).takeUnretainedValue().clip += 1 } }
    add("Do") { scanner, i in
        let c = Unmanaged<Count>.fromOpaque(i!).takeUnretainedValue()
        var n: UnsafePointer<CChar>?
        guard CGPDFScannerPopName(scanner, &n), let n else { return }
        let cs = CGPDFScannerGetContentStream(scanner)
        guard let obj = CGPDFContentStreamGetResource(cs, "XObject", n) else { return }
        var s: CGPDFStreamRef?
        guard CGPDFObjectGetValue(obj, .stream, &s), let s, let d = CGPDFStreamGetDictionary(s) else { return }
        var sub: UnsafePointer<CChar>?
        CGPDFDictionaryGetName(d, "Subtype", &sub)
        let kind = sub.map { String(cString: $0) }
        if kind == "Image" { c.image += 1 }
        if kind == "Form" {
            CGPDFScannerScan(CGPDFScannerCreate(CGPDFContentStreamCreateWithStream(s, d, cs), table, i))
        }
    }
    let cs = CGPDFContentStreamCreateWithPage(page)
    let sc = CGPDFScannerCreate(cs, table, Unmanaged.passUnretained(c).toOpaque())
    CGPDFScannerScan(sc)
    return c
}

// --- Rendu et comparaison -------------------------------------------------------------------------

let srgb = CGColorSpace(name: CGColorSpace.sRGB)!
struct Pixels { var w: Int; var h: Int; var d: [UInt8] }
func context(_ w: Int, _ h: Int) -> CGContext {
    let c = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: srgb,
                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    c.setFillColor(CGColor(colorSpace: srgb, components: [1, 1, 1, 1])!)
    c.fill(CGRect(x: 0, y: 0, width: w, height: h))
    return c
}
func pixels(_ c: CGContext) -> Pixels {
    let n = c.width * c.height * 4
    return Pixels(w: c.width, h: c.height, d: Array(UnsafeBufferPointer(start: c.data!.assumingMemoryBound(to: UInt8.self), count: n)))
}
func render(_ page: CGPDFPage, _ scale: CGFloat) -> CGContext {
    let b = page.getBoxRect(.mediaBox)
    let w = Int((b.width * scale).rounded()), h = Int((b.height * scale).rounded())
    let c = context(w, h)
    // Même repère que l'aperçu : origine en haut à gauche de la page, échelle exacte.
    c.translateBy(x: 0, y: CGFloat(h) - b.height * scale)
    c.scaleBy(x: scale, y: scale)
    c.interpolationQuality = .high
    // Lissage en niveaux de gris, sans épaississement du texte ni calage sur la grille.
    c.setShouldSmoothFonts(false)
    c.setAllowsFontSubpixelPositioning(true); c.setShouldSubpixelPositionFonts(true)
    c.setAllowsFontSubpixelQuantization(false); c.setShouldSubpixelQuantizeFonts(false)
    c.drawPDFPage(page)
    return c
}
func loadPNG(_ path: String) -> Pixels? {
    guard let src = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
          let img = CGImageSourceCreateImageAtIndex(src, 0, nil) else { return nil }
    let c = context(img.width, img.height)
    c.draw(img.copy(colorSpace: srgb) ?? img, in: CGRect(x: 0, y: 0, width: img.width, height: img.height))
    return pixels(c)
}
func savePNG(_ c: CGContext, _ path: String) {
    let rep = NSBitmapImageRep(cgImage: c.makeImage()!)
    try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
}
/// Écart moyen, plus grand écart moyen d'un bloc de 8 × 8 px, part des pixels qui diffèrent de plus de 64.
func compare(_ a: Pixels, _ b: Pixels) -> (mean: Double, block: Double, at: (Int, Int), big: Double) {
    var total = 0.0, worst = 0.0, at = (0, 0), big = 0
    let bs = 8
    for by in stride(from: 0, to: a.h, by: bs) {
        for bx in stride(from: 0, to: a.w, by: bs) {
            var s = 0, n = 0
            for y in by..<min(by + bs, a.h) {
                for x in bx..<min(bx + bs, a.w) {
                    let i = (y * a.w + x) * 4
                    var d = 0
                    for k in 0..<3 { d += abs(Int(a.d[i + k]) - Int(b.d[i + k])) }
                    if d > 64 * 3 { big += 1 }
                    s += d; n += 3
                }
            }
            total += Double(s)
            let m = Double(s) / Double(n)
            if m > worst && n == bs * bs * 3 { worst = m; at = (bx, by) }
        }
    }
    return (total / Double(a.w * a.h * 3), worst, at, Double(big) / Double(a.w * a.h))
}

// --- Contrôles ------------------------------------------------------------------------------------

print("fichier : \(files[0])")
print("pages : \(doc.numberOfPages)   titre : \(kit.documentAttributes?[PDFDocumentAttribute.titleAttribute] ?? "—")")
var allText = ""
for i in 1...doc.numberOfPages {
    let page = doc.page(at: i)!
    let b = page.getBoxRect(.mediaBox)
    let known: [(String, Double, Double)] = [("A4", 595.276, 841.89), ("A3", 841.89, 1190.552), ("Letter", 612, 792), ("écran", 540, 960)]
    let format = known.first { abs(min(b.width, b.height) - $0.1) < 0.05 && abs(max(b.width, b.height) - $0.2) < 0.05 }?.0
    if format == nil { failures.append("page \(i) : format \(b.width) × \(b.height)") }
    let f = fonts(of: page), ops = operators(of: page)
    for x in f where !x.embedded || !x.unicode { failures.append("page \(i) : police \(x.name) incorporée=\(x.embedded) ToUnicode=\(x.unicode)") }
    if f.isEmpty || ops.text == 0 { failures.append("page \(i) : aucun texte réel") }
    // Une couverture n'a que deux tracés, mais du texte.
    if ops.path < 10 && ops.text < 3 { failures.append("page \(i) : page aplatie ?") }
    let text = kit.page(at: i - 1)?.string ?? ""
    allText += text + "\n"
    print("page \(i) : \(String(format: "%.2f × %.2f", b.width, b.height)) \(format ?? "?")  tracés=\(ops.path) textes=\(ops.text) images=\(ops.image) découpes=\(ops.clip)  polices : "
        + f.map { "\($0.name)\($0.embedded ? " (incorporée)" : " (ABSENTE)")" }.sorted().joined(separator: ", "))
    let c = render(page, 2)
    let out = i == 1 ? files[1] : files[1].replacingOccurrences(of: ".png", with: "-\(i).png")
    savePNG(c, out)
    if i <= previews.count {
        guard let p = loadPNG(previews[i - 1]) else { failures.append("aperçu illisible : \(previews[i - 1])"); continue }
        let r = pixels(c)
        if p.w != r.w || p.h != r.h { failures.append("page \(i) : tailles \(r.w)×\(r.h) et \(p.w)×\(p.h)"); continue }
        let d = compare(r, p)
        print(String(format: "ecart page %d : moyen %.3f  pire bloc %.1f en (%d, %d)  pixels >64 %.4f %%", i, d.mean, d.block, d.at.0, d.at.1, d.big * 100))
        if d.mean > 1.0 || d.block > 40 { failures.append(String(format: "page %d : écart %.2f / bloc %.1f", i, d.mean, d.block)) }
    }
}
let flat = allText.split(whereSeparator: \.isWhitespace).joined(separator: " ")
for e in expected {
    let want = e.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    if !flat.contains(want) { failures.append("texte introuvable : \(e)") }
}
if flat.contains("\u{fffd}") { failures.append("caractères de remplacement dans le texte extrait") }
print("texte extrait : \(flat.count) caractères — \(flat.prefix(160))")
print(failures.isEmpty ? "OK" : "ECHEC\n  " + failures.joined(separator: "\n  "))
exit(failures.isEmpty ? 0 : 1)
