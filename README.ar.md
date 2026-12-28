<div dir="rtl">

<p align="center"><img src="docs/sign.svg" width="72" height="72" alt=""></p>
<h1 align="center">Grepback: سيرة كلمة</h1>
<p align="center"><b>اكتب أي كلمة، وشاهد سيرتها في شيفرتك: متى ظهرت، وكم مرة وردت، ومتى اختفت، ولماذا.</b></p>
<p align="center"><a href="README.md">English</a> | العربية</p>

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/boston-ar-dark.png"><img src="docs/boston-ar.png" alt="الكلمة Boston في مشروع python-stdnum مرسومة شكلًا بين طبقات السنين، والأحدث في الأعلى. تبدأ رفيعة في يوليو 2010، وتتسع كل سنة حتى 526 مرة، ثم تنقطع دفعة واحدة في 3 مايو 2026."></picture>

<div dir="ltr">

```
grepback Boston
```

</div>

في مكتبة بايثون لأرقام الهوية ورد شارع في بوسطن في 524 ملفًا من 804 ملفات: العنوان البريدي في نص الرخصة. وفي مايو 2026 حذف تغيير واحد المرات الـ526 كلها. ولن تجد ذلك بالبحث في ملفات اليوم.

**وما لا يفعله:** يعدّ الكلمات ولا يفهم الشيفرة. ولسؤال واحد فقط يكون git وحده في الغالب بالسرعة نفسها (<code dir="ltr">git log -S</code>). فائدة Grepback في السؤال الثاني، وفي رؤية السيرة كلها بنظرة واحدة، وفي فحص لا يحتاج أحد إلى تذكّره.

| سؤالك | ما تكتبه |
|---|---|
| هل كان هذا هنا من قبل، ولماذا اختفى؟ | <code dir="ltr">grepback getUser --why</code> |
| الجواب نفسه في أسطر قليلة، ولوكلاء البرمجة أيضًا | <code dir="ltr">grepback getUser --was</code> |
| متى يختفي الاسم القديم؟ | <code dir="ltr">grepback getUser --to fetchUser</code> |
| أوقف البناء إن زاد الاسم القديم من جديد | <code dir="ltr">grepback getUser --at-most 8</code> |
| ما الذي ظهر وما الذي اختفى منذ آخر إصدار؟ | <code dir="ltr">grepback --new v2.1</code> |
| السجل كله في صفحة واحدة لأي متصفح، حتى بلا إنترنت | <code dir="ltr">grepback --page history.html</code> |

ولخادم الويب يكتب <code dir="ltr">grepback --page site/</code> الصفحة أجزاءً، فتُفتح بسرعة حتى في مشروع كبير. ولمشروع غيرك أضف <code dir="ltr">--public</code>، فلا تعرض الصفحة أوصاف التغييرات ولا أسطر الشيفرة. البرنامج يتكلم الإنجليزية، والصفحة بالعربية والإنجليزية.

## لا تدع الاسم القديم يزداد من جديد

على GitHub تكفي هذه الأسطر. فإن أضاف أحد <code dir="ltr">getUser</code> تاسعة، فشل البناء:

<div dir="ltr">

```yaml
- uses: actions/checkout@v7
- uses: Mabdelbaky1-lab/grepback@v1
  with: { words: getUser, at-most: 8 }
```

</div>

وعند المقارنة بالفرع الرئيسي بدل العدد يعرض الأسطر الجديدة أيضًا. لذلك ولـGitLab وللفحص قبل الدفع (push): <a href="docs/build.md">docs/build.md</a>. ولوكلاء البرمجة عشرة أسطر جاهزة للصق: <a href="docs/agents.md">docs/agents.md</a>. (كلاهما بالإنجليزية.)

## كيف تحصل عليه

- **جاهز للتشغيل** على Mac وWindows وLinux: <a href="https://github.com/Mabdelbaky1-lab/grepback/releases/latest">أحدث إصدار</a>. فُكّ ضغطه وضع <code dir="ltr">grepback</code> حيث توجد برامجك الأخرى. لا يحمل توقيعًا مدفوعًا، لذلك يحذّر Mac وWindows منه إن نُزّل عبر المتصفح. والطريقة التالية بلا تحذير.
- **باستخدام Rust:** <code dir="ltr">cargo install --locked --git https://github.com/Mabdelbaky1-lab/grepback grepback</code>
- **من المصدر،** مع صفحة للمشاهدة (<code dir="ltr">lab/page.html</code>): <code dir="ltr">./build.sh</code>. يحتاج إلى Rust وPython بلا أي مكتبة أخرى، وجُرّب مع Rust 1.101، ويُفترض أن يعمل من 1.82.

ثم جرّبه على المشروع الظاهر في الصورة:

<div dir="ltr">

```
git clone https://github.com/arthurdejong/python-stdnum
cd python-stdnum
grepback Boston
grepback Boston --why
```

</div>

<img src="docs/film-ar.gif" width="720" alt="فيلم من 15 ثانية: تُكتب الكلمة Boston، ويتغير شكلها مع كل حرف، ثم يحدد خط اليوم الذي انقطعت فيه، وبجانبه وصف التغيير وآخر الأسطر.">

## ما يعد به

- **العدد صحيح، أو لا يُعرض.** قارن برنامج ثانٍ كُتب مستقلًا ملايين الأعداد بما في git، ولم يختلف منها شيء. ولا يقول إن كلمة لم ترد قط إلا بعد البحث في كل فروع نسختك، ما دُمج منها وما لم يُدمج، وفي الملفات المستثناة. وإن تعذّر البحث في كل شيء قال ذلك.
- **يقرأ فقط.** يكتب قائمته في <code dir="ltr">.git/grepback</code>، والصفحة حيث تطلب. ولا يخرج شيء من حاسوبك.
- **يقول ما حدث، لا من المذنب.** لا يذكر اسم كاتب التغيير إلا حين تسأل عن تغيير بعينه (<code dir="ltr">--why</code> و<code dir="ltr">--came</code> و<code dir="ltr">--at</code>)، وفي نافذتك أنت، كما يفعل git. أما الصفحات فتُحذف منها أسماؤهم الكاملة.
- **يُخفي ما يشبه كلمات المرور.** هذه قواعد وليست ضمانًا.

## السرعة

يحفظ git معظم نسخ الملف على شكل فروق عن نسخة أخرى. ويقرأ Grepback هذه الفروق ويعدّ كلمات السجل كلها دفعة واحدة: <a href="docs/how.md">الشرح في صفحة واحدة، بالإنجليزية</a>.

| سجل git نفسه، 24,652 تغييرًا، على Apple M5 بعشرة معالجات، 28 ديسمبر 2026 | الزمن |
|---|---|
| Grepback، السؤال الأول (يعدّ الكلمات كلها) | 1.3 ثانية |
| Grepback، كل سؤال بعده | 0.02 ثانية |
| <code dir="ltr">git log -S</code>، كل سؤال | 4.6 ثانية |
| <code dir="ltr">git log -S</code> موزّعًا على عشر عمليات، كل سؤال | 1.1 ثانية |

الوسط من خمس مرات، بالبرنامج <code dir="ltr">proof/times.py</code>.

---

يعرض <code dir="ltr">grepback --help</code> كل شيء، ويشغّل <code dir="ltr">./check.sh</code> كل الفحوص. مجاني برخصة MIT. ساعدت أدوات الذكاء الاصطناعي في العمل.

</div>
