// A mutable cell owns a shared immutable buffer. Keeping integer arrays unboxed
// (`Ints`) eliminates 4x memory traffic on thaw/push/peek/poke/sort/freeze and
// upgrades lazily to `Boxed` only if a non-Int element is stored.
pub enum PurustSTBuf {
    Empty,
    Int32s(perceus_ptr::PerceusPtr<Vec<i32>>),
    Ints(perceus_ptr::PerceusPtr<Vec<i64>>),
    Numbers(perceus_ptr::PerceusPtr<Vec<f64>>),
    Bools(perceus_ptr::PerceusPtr<Vec<bool>>),
    Boxed(perceus_ptr::PerceusPtr<Vec<crate::UnknownType>>),
}

impl PurustSTBuf {
    #[inline]
    fn from_boxed_slice(slice: &[crate::UnknownType]) -> PurustSTBuf {
        let Some(first) = slice.first() else {
            return PurustSTBuf::Empty;
        };
        match first.resolve() {
            crate::Value::Int(_) => {
                let mut out32 = Vec::with_capacity(slice.len());
                let mut all_i32 = true;
                for item in slice {
                    if let crate::Value::Int(n) = item.resolve() {
                        if let Ok(n32) = i32::try_from(*n) {
                            out32.push(n32);
                        } else {
                            all_i32 = false;
                            break;
                        }
                    } else {
                        all_i32 = false;
                        break;
                    }
                }
                if all_i32 { return PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::new(out32)); }
                let mut out = Vec::with_capacity(slice.len());
                let mut ok = true;
                for item in slice {
                    if let crate::Value::Int(n) = item.resolve() {
                        out.push(*n);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { return PurustSTBuf::Ints(perceus_ptr::PerceusPtr::new(out)); }
            }
            crate::Value::Number(_) => {
                let mut out = Vec::with_capacity(slice.len());
                let mut ok = true;
                for item in slice {
                    if let crate::Value::Number(x) = item.resolve() {
                        out.push(*x);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { return PurustSTBuf::Numbers(perceus_ptr::PerceusPtr::new(out)); }
            }
            crate::Value::Bool(_) => {
                let mut out = Vec::with_capacity(slice.len());
                let mut ok = true;
                for item in slice {
                    if let crate::Value::Bool(b) = item.resolve() {
                        out.push(*b);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { return PurustSTBuf::Bools(perceus_ptr::PerceusPtr::new(out)); }
            }
            _ => {}
        }
        PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::new(slice.to_vec()))
    }

    #[inline(always)]
    pub fn len(&self) -> usize {
        match self {
            PurustSTBuf::Empty => 0,
            PurustSTBuf::Int32s(v) => v.len(),
            PurustSTBuf::Ints(v) => v.len(),
            PurustSTBuf::Numbers(v) => v.len(),
            PurustSTBuf::Bools(v) => v.len(),
            PurustSTBuf::Boxed(v) => v.len(),
        }
    }

    #[inline]
    fn promote_i32_to_i64(&mut self) -> &mut perceus_ptr::PerceusPtr<Vec<i64>> {
        if let PurustSTBuf::Int32s(v) = self {
            let widened: Vec<i64> = v.iter().map(|&x| x as i64).collect();
            *self = PurustSTBuf::Ints(perceus_ptr::PerceusPtr::new(widened));
        }
        match self {
            PurustSTBuf::Ints(v) => v,
            _ => unreachable!(),
        }
    }

    #[inline]
    fn to_boxed(&mut self) -> &mut perceus_ptr::PerceusPtr<Vec<crate::UnknownType>> {
        match self {
            PurustSTBuf::Empty => {
                *self = PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::new(Vec::new()));
            }
            PurustSTBuf::Int32s(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Int(x as i64)).collect();
                *self = PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::new(boxed));
            }
            PurustSTBuf::Ints(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Int(x)).collect();
                *self = PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::new(boxed));
            }
            PurustSTBuf::Numbers(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Number(x)).collect();
                *self = PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::new(boxed));
            }
            PurustSTBuf::Bools(v) => {
                let boxed: Vec<crate::UnknownType> = v.iter().map(|&x| crate::Value::Bool(x)).collect();
                *self = PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::new(boxed));
            }
            PurustSTBuf::Boxed(_) => {}
        }
        match self {
            PurustSTBuf::Boxed(v) => v,
            _ => unreachable!(),
        }
    }

    #[inline(always)]
    pub fn get(&self, index: usize) -> Option<crate::UnknownType> {
        match self {
            PurustSTBuf::Empty => None,
            PurustSTBuf::Int32s(v) => v.get(index).map(|&x| crate::Value::Int(x as i64)),
            PurustSTBuf::Ints(v) => v.get(index).map(|&x| crate::Value::Int(x)),
            PurustSTBuf::Numbers(v) => v.get(index).map(|&x| crate::Value::Number(x)),
            PurustSTBuf::Bools(v) => v.get(index).map(|&x| crate::Value::Bool(x)),
            PurustSTBuf::Boxed(v) => v.get(index).cloned(),
        }
    }

    #[inline(always)]
    pub fn set(&mut self, index: usize, value: crate::UnknownType) -> bool {
        if index >= self.len() {
            return false;
        }
        match self {
            PurustSTBuf::Empty => false,
            PurustSTBuf::Int32s(v) => {
                if let crate::Value::Int(n) = value {
                    if let Ok(n32) = i32::try_from(n) {
                        perceus_ptr::PerceusPtr::make_mut(v)[index] = n32;
                        return true;
                    }
                    let wide = self.promote_i32_to_i64();
                    perceus_ptr::PerceusPtr::make_mut(wide)[index] = n;
                    return true;
                }
                let boxed = self.to_boxed();
                perceus_ptr::PerceusPtr::make_mut(boxed)[index] = value;
                true
            }
            PurustSTBuf::Ints(v) => {
                if let crate::Value::Int(n) = value {
                    perceus_ptr::PerceusPtr::make_mut(v)[index] = n;
                    return true;
                }
                let boxed = self.to_boxed();
                perceus_ptr::PerceusPtr::make_mut(boxed)[index] = value;
                true
            }
            PurustSTBuf::Numbers(v) => {
                if let crate::Value::Number(x) = value {
                    perceus_ptr::PerceusPtr::make_mut(v)[index] = x;
                    return true;
                }
                let boxed = self.to_boxed();
                perceus_ptr::PerceusPtr::make_mut(boxed)[index] = value;
                true
            }
            PurustSTBuf::Bools(v) => {
                if let crate::Value::Bool(b) = value {
                    perceus_ptr::PerceusPtr::make_mut(v)[index] = b;
                    return true;
                }
                let boxed = self.to_boxed();
                perceus_ptr::PerceusPtr::make_mut(boxed)[index] = value;
                true
            }
            PurustSTBuf::Boxed(v) => {
                perceus_ptr::PerceusPtr::make_mut(v)[index] = value;
                true
            }
        }
    }
}

pub struct PurustSTArray(perceus_ptr::CellLock<PurustSTBuf>);

impl purust_core::PurustFreeze for PurustSTArray {}

impl PurustSTArray {
    #[inline(always)]
    pub fn lock(&self) -> perceus_ptr::CellLockGuard<'_, PurustSTBuf> {
        self.0.lock()
    }
}

#[inline(always)]
pub fn purust_st_array(value: &crate::UnknownType) -> &PurustSTArray {
    value.unwrap_class::<PurustSTArray>()
}

#[inline(always)]
fn purust_st_array_box(buf: PurustSTBuf) -> crate::UnknownType {
    crate::Value::FastPerceus(purust_core::PurustPerceus::from_perceus(
        perceus_ptr::PerceusPtr::new(PurustSTArray(perceus_ptr::CellLock::new(buf))),
    ))
}

fn purust_st_array_removed(
    just: crate::UnknownType,
    nothing: crate::UnknownType,
    value: Option<crate::UnknownType>,
) -> crate::UnknownType {
    match value {
        Some(value) => just.unwrap_func1()(value),
        None => nothing,
    }
}

#[inline]
pub fn Data_Array_ST_new_now() -> crate::UnknownType {
    purust_st_array_box(PurustSTBuf::Empty)
}

pub fn Data_Array_ST_new() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(|_| Data_Array_ST_new_now()))
}

#[inline]
pub fn Data_Array_ST_unsafeFreeze_now(array: crate::UnknownType) -> crate::UnknownType {
    match &*purust_st_array(&array).lock() {
        PurustSTBuf::Empty => crate::Value::EmptyArray,
        PurustSTBuf::Int32s(v) => if v.is_empty() { crate::Value::EmptyArray } else { crate::Value::Int32Array(v.clone()) },
        PurustSTBuf::Ints(v) => if v.is_empty() { crate::Value::EmptyArray } else { crate::Value::IntArray(v.clone()) },
        PurustSTBuf::Numbers(v) => if v.is_empty() { crate::Value::EmptyArray } else { crate::Value::NumberArray(v.clone()) },
        PurustSTBuf::Bools(v) => crate::mk_array(v.iter().map(|&b| crate::Value::Bool(b)).collect()),
        PurustSTBuf::Boxed(v) => if v.is_empty() { crate::Value::EmptyArray } else { crate::Value::Array(v.clone()) },
    }
}

pub fn Data_Array_ST_unsafeFreezeImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_unsafeFreeze_now))
}

#[inline]
pub fn Data_Array_ST_unsafeThaw_now(array: crate::UnknownType) -> crate::UnknownType {
    let buf = match array.resolve() {
        crate::Value::EmptyArray => PurustSTBuf::Empty,
        crate::Value::Int32Array(v) => PurustSTBuf::Int32s(v.clone()),
        crate::Value::IntArray(v) => PurustSTBuf::Ints(v.clone()),
        crate::Value::NumberArray(v) => PurustSTBuf::Numbers(v.clone()),
        crate::Value::Array(v) => PurustSTBuf::from_boxed_slice(v.as_slice()),
        _ => PurustSTBuf::from_boxed_slice(array.unwrap_array().as_slice()),
    };
    purust_st_array_box(buf)
}

pub fn Data_Array_ST_unsafeThawImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_unsafeThaw_now))
}

#[inline]
pub fn Data_Array_ST_freeze_now(array: crate::UnknownType) -> crate::UnknownType {
    match &*purust_st_array(&array).lock() {
        PurustSTBuf::Empty => crate::Value::EmptyArray,
        PurustSTBuf::Int32s(v) => crate::mk_int32_array(v.as_ref().clone()),
        PurustSTBuf::Ints(v) => crate::mk_int_array(v.as_ref().clone()),
        PurustSTBuf::Numbers(v) => crate::mk_number_array(v.as_ref().clone()),
        PurustSTBuf::Bools(v) => crate::mk_array(v.iter().map(|&b| crate::Value::Bool(b)).collect()),
        PurustSTBuf::Boxed(v) => crate::mk_array(v.as_ref().clone()),
    }
}

pub fn Data_Array_ST_freezeImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_freeze_now))
}

#[inline]
pub fn Data_Array_ST_thaw_now(array: crate::UnknownType) -> crate::UnknownType {
    let mut array = std::mem::ManuallyDrop::new(array);
    let buf = match &mut *array {
        crate::Value::EmptyArray => PurustSTBuf::Empty,
        crate::Value::Int32Array(v) => {
            if v.is_unique() { PurustSTBuf::Int32s(unsafe { std::ptr::read(v) }) }
            else { let out = PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::new(v.as_ref().clone())); drop(std::mem::ManuallyDrop::into_inner(array)); out }
        }
        crate::Value::IntArray(v) => {
            if v.is_unique() { PurustSTBuf::Ints(unsafe { std::ptr::read(v) }) }
            else { let out = PurustSTBuf::Ints(perceus_ptr::PerceusPtr::new(v.as_ref().clone())); drop(std::mem::ManuallyDrop::into_inner(array)); out }
        }
        crate::Value::NumberArray(v) => {
            if v.is_unique() { PurustSTBuf::Numbers(unsafe { std::ptr::read(v) }) }
            else { let out = PurustSTBuf::Numbers(perceus_ptr::PerceusPtr::new(v.as_ref().clone())); drop(std::mem::ManuallyDrop::into_inner(array)); out }
        }
        crate::Value::Array(v) => {
            let slice = v.as_slice();
            match slice.first().map(|x| x.resolve()) {
                None => { drop(std::mem::ManuallyDrop::into_inner(array)); PurustSTBuf::Empty }
                Some(crate::Value::Int(_)) | Some(crate::Value::Number(_)) | Some(crate::Value::Bool(_)) => {
                    let out = PurustSTBuf::from_boxed_slice(slice);
                    drop(std::mem::ManuallyDrop::into_inner(array));
                    out
                }
                _ => {
                    if v.is_unique() { PurustSTBuf::Boxed(unsafe { std::ptr::read(v) }) }
                    else { let out = PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::new(v.as_ref().clone())); drop(std::mem::ManuallyDrop::into_inner(array)); out }
                }
            }
        }
        _ => {
            let other = std::mem::ManuallyDrop::into_inner(array);
            match other.resolve() {
                crate::Value::EmptyArray => PurustSTBuf::Empty,
                crate::Value::Int32Array(v) => PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::new(v.as_ref().clone())),
                crate::Value::IntArray(v) => PurustSTBuf::Ints(perceus_ptr::PerceusPtr::new(v.as_ref().clone())),
                crate::Value::NumberArray(v) => PurustSTBuf::Numbers(perceus_ptr::PerceusPtr::new(v.as_ref().clone())),
                crate::Value::Array(v) => PurustSTBuf::from_boxed_slice(v.as_slice()),
                _ => PurustSTBuf::from_boxed_slice(other.unwrap_array().as_slice()),
            }
        }
    };
    purust_st_array_box(buf)
}

pub fn Data_Array_ST_thawImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_thaw_now))
}

#[inline]
pub fn Data_Array_ST_clone_now(array: crate::UnknownType) -> crate::UnknownType {
    let buf = match &*purust_st_array(&array).lock() {
        PurustSTBuf::Empty => PurustSTBuf::Empty,
        PurustSTBuf::Int32s(v) => PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::new(v.as_ref().clone())),
        PurustSTBuf::Ints(v) => PurustSTBuf::Ints(perceus_ptr::PerceusPtr::new(v.as_ref().clone())),
        PurustSTBuf::Numbers(v) => PurustSTBuf::Numbers(perceus_ptr::PerceusPtr::new(v.as_ref().clone())),
        PurustSTBuf::Bools(v) => PurustSTBuf::Bools(perceus_ptr::PerceusPtr::new(v.as_ref().clone())),
        PurustSTBuf::Boxed(v) => PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::new(v.as_ref().clone())),
    };
    purust_st_array_box(buf)
}

pub fn Data_Array_ST_cloneImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_clone_now))
}

#[inline]
pub fn Data_Array_ST_length_ref_now(array: &crate::UnknownType) -> crate::UnknownType {
    crate::mk_int(purust_st_array(array).lock().len() as i64)
}

#[inline]
pub fn Data_Array_ST_length_now(array: crate::UnknownType) -> crate::UnknownType {
    Data_Array_ST_length_ref_now(&array)
}

pub fn Data_Array_ST_lengthImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(Data_Array_ST_length_now))
}

#[inline(always)]
pub fn Data_Array_ST_peek_now(index: i64, array: &crate::UnknownType) -> Option<crate::UnknownType> {
    usize::try_from(index).ok()
        .and_then(|index| purust_st_array(array).lock().get(index))
}

pub fn Data_Array_ST_peekImpl() -> crate::UnknownType {
    crate::Value::Func4(purust_core::Func4::Static(|just, nothing, index, array| {
        let value = Data_Array_ST_peek_now(index.unwrap_int(), &array);
        purust_st_array_removed(just, nothing, value)
    }))
}

#[inline(always)]
pub fn Data_Array_ST_poke_ref_now(index: i64, value: crate::UnknownType, array: &crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(array);
    let mut buf = cell.lock();
    let Some(idx) = usize::try_from(index).ok().filter(|&i| i < buf.len()) else {
        return crate::Value::Bool(false);
    };
    match &mut *buf {
        PurustSTBuf::Empty => return crate::Value::Bool(false),
        PurustSTBuf::Int32s(v) => {
            if let crate::Value::Int(n) = value {
                if let Ok(n32) = i32::try_from(n) {
                    perceus_ptr::PerceusPtr::make_mut(v)[idx] = n32;
                    return crate::Value::Bool(true);
                }
                let wide = buf.promote_i32_to_i64();
                perceus_ptr::PerceusPtr::make_mut(wide)[idx] = n;
                return crate::Value::Bool(true);
            }
            let boxed = buf.to_boxed();
            perceus_ptr::PerceusPtr::make_mut(boxed)[idx] = value;
            crate::Value::Bool(true)
        }
        PurustSTBuf::Ints(v) => {
            if let crate::Value::Int(n) = value {
                perceus_ptr::PerceusPtr::make_mut(v)[idx] = n;
                return crate::Value::Bool(true);
            }
            let boxed = buf.to_boxed();
            perceus_ptr::PerceusPtr::make_mut(boxed)[idx] = value;
            crate::Value::Bool(true)
        }
        PurustSTBuf::Numbers(v) => {
            if let crate::Value::Number(x) = value {
                perceus_ptr::PerceusPtr::make_mut(v)[idx] = x;
                return crate::Value::Bool(true);
            }
            let boxed = buf.to_boxed();
            perceus_ptr::PerceusPtr::make_mut(boxed)[idx] = value;
            crate::Value::Bool(true)
        }
        PurustSTBuf::Bools(v) => {
            if let crate::Value::Bool(b) = value {
                perceus_ptr::PerceusPtr::make_mut(v)[idx] = b;
                return crate::Value::Bool(true);
            }
            let boxed = buf.to_boxed();
            perceus_ptr::PerceusPtr::make_mut(boxed)[idx] = value;
            crate::Value::Bool(true)
        }
        PurustSTBuf::Boxed(v) => {
            perceus_ptr::PerceusPtr::make_mut(v)[idx] = value;
            crate::Value::Bool(true)
        }
    }
}

#[inline]
pub fn Data_Array_ST_poke_now(index: i64, value: crate::UnknownType, array: crate::UnknownType) -> crate::UnknownType {
    Data_Array_ST_poke_ref_now(index, value, &array)
}

pub fn Data_Array_ST_pokeImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Static(|index, value, array| {
        Data_Array_ST_poke_ref_now(index.unwrap_int(), value, &array)
    }))
}

#[inline(always)]
pub fn Data_Array_ST_pop_now(array: &crate::UnknownType) -> Option<crate::UnknownType> {
    match &mut *purust_st_array(array).lock() {
        PurustSTBuf::Empty => None,
        PurustSTBuf::Int32s(v) => perceus_ptr::PerceusPtr::make_mut(v).pop().map(|x| crate::Value::Int(x as i64)),
        PurustSTBuf::Ints(v) => perceus_ptr::PerceusPtr::make_mut(v).pop().map(crate::Value::Int),
        PurustSTBuf::Numbers(v) => perceus_ptr::PerceusPtr::make_mut(v).pop().map(crate::Value::Number),
        PurustSTBuf::Bools(v) => perceus_ptr::PerceusPtr::make_mut(v).pop().map(crate::Value::Bool),
        PurustSTBuf::Boxed(v) => perceus_ptr::PerceusPtr::make_mut(v).pop(),
    }
}

pub fn Data_Array_ST_popImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Static(|just, nothing, array| {
        let value = Data_Array_ST_pop_now(&array);
        purust_st_array_removed(just, nothing, value)
    }))
}

pub fn Data_Array_ST_shiftImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Static(|just, nothing, array| {
        let cell = purust_st_array(&array);
        let value = {
            let mut buf = cell.lock();
            match &mut *buf {
                PurustSTBuf::Empty => None,
                PurustSTBuf::Int32s(v) => {
                    if v.is_empty() { None } else { Some(crate::Value::Int(perceus_ptr::PerceusPtr::make_mut(v).remove(0) as i64)) }
                }
                PurustSTBuf::Ints(v) => {
                    if v.is_empty() { None } else { Some(crate::Value::Int(perceus_ptr::PerceusPtr::make_mut(v).remove(0))) }
                }
                PurustSTBuf::Numbers(v) => {
                    if v.is_empty() { None } else { Some(crate::Value::Number(perceus_ptr::PerceusPtr::make_mut(v).remove(0))) }
                }
                PurustSTBuf::Bools(v) => {
                    if v.is_empty() { None } else { Some(crate::Value::Bool(perceus_ptr::PerceusPtr::make_mut(v).remove(0))) }
                }
                PurustSTBuf::Boxed(v) => {
                    if v.is_empty() { None } else { Some(perceus_ptr::PerceusPtr::make_mut(v).remove(0)) }
                }
            }
        };
        purust_st_array_removed(just, nothing, value)
    }))
}

#[inline(always)]
pub fn Data_Array_ST_push_ref_now(value: crate::UnknownType, array: &crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(array);
    let mut buf = cell.lock();
    let len = match &mut *buf {
        PurustSTBuf::Empty => match value {
            crate::Value::Int(n) => {
                if let Ok(n32) = i32::try_from(n) {
                    let mut v = Vec::with_capacity(16);
                    v.push(n32);
                    *buf = PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::new(v));
                } else {
                    let mut v = Vec::with_capacity(16);
                    v.push(n);
                    *buf = PurustSTBuf::Ints(perceus_ptr::PerceusPtr::new(v));
                }
                1
            }
            crate::Value::Number(x) => {
                let mut v = Vec::with_capacity(16);
                v.push(x);
                *buf = PurustSTBuf::Numbers(perceus_ptr::PerceusPtr::new(v));
                1
            }
            crate::Value::Bool(b) => {
                let mut v = Vec::with_capacity(16);
                v.push(b);
                *buf = PurustSTBuf::Bools(perceus_ptr::PerceusPtr::new(v));
                1
            }
            other => {
                let mut v = Vec::with_capacity(16);
                v.push(other);
                *buf = PurustSTBuf::Boxed(perceus_ptr::PerceusPtr::new(v));
                1
            }
        },
        PurustSTBuf::Int32s(v) => {
            if let crate::Value::Int(n) = value {
                if let Ok(n32) = i32::try_from(n) {
                    let vec = perceus_ptr::PerceusPtr::make_mut(v);
                    vec.push(n32);
                    vec.len()
                } else {
                    let wide = buf.promote_i32_to_i64();
                    let vec = perceus_ptr::PerceusPtr::make_mut(wide);
                    vec.push(n);
                    vec.len()
                }
            } else {
                let boxed = buf.to_boxed();
                let vec = perceus_ptr::PerceusPtr::make_mut(boxed);
                vec.push(value);
                vec.len()
            }
        }
        PurustSTBuf::Ints(v) => {
            if let crate::Value::Int(n) = value {
                let vec = perceus_ptr::PerceusPtr::make_mut(v);
                vec.push(n);
                vec.len()
            } else {
                let boxed = buf.to_boxed();
                let vec = perceus_ptr::PerceusPtr::make_mut(boxed);
                vec.push(value);
                vec.len()
            }
        }
        PurustSTBuf::Numbers(v) => {
            if let crate::Value::Number(x) = value {
                let vec = perceus_ptr::PerceusPtr::make_mut(v);
                vec.push(x);
                vec.len()
            } else {
                let boxed = buf.to_boxed();
                let vec = perceus_ptr::PerceusPtr::make_mut(boxed);
                vec.push(value);
                vec.len()
            }
        }
        PurustSTBuf::Bools(v) => {
            if let crate::Value::Bool(b) = value {
                let vec = perceus_ptr::PerceusPtr::make_mut(v);
                vec.push(b);
                vec.len()
            } else {
                let boxed = buf.to_boxed();
                let vec = perceus_ptr::PerceusPtr::make_mut(boxed);
                vec.push(value);
                vec.len()
            }
        }
        PurustSTBuf::Boxed(v) => {
            let vec = perceus_ptr::PerceusPtr::make_mut(v);
            vec.push(value);
            vec.len()
        }
    };
    crate::mk_int(len as i64)
}

#[inline]
pub fn Data_Array_ST_push_now(value: crate::UnknownType, array: crate::UnknownType) -> crate::UnknownType {
    Data_Array_ST_push_ref_now(value, &array)
}

pub fn Data_Array_ST_pushImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Static(Data_Array_ST_push_now))
}

#[inline]
pub fn Data_Array_ST_pushAll_now(inserted: crate::UnknownType, array: crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    let mut buf = cell.lock();
    match (inserted.resolve(), &mut *buf) {
        (crate::Value::Int32Array(ins), PurustSTBuf::Empty) => {
            let len = ins.len();
            *buf = PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::new(ins.as_ref().clone()));
            return crate::mk_int(len as i64);
        }
        (crate::Value::Int32Array(ins), PurustSTBuf::Int32s(v)) => {
            let vec = perceus_ptr::PerceusPtr::make_mut(v);
            vec.extend_from_slice(ins.as_slice());
            return crate::mk_int(vec.len() as i64);
        }
        (crate::Value::Int32Array(ins), PurustSTBuf::Ints(v)) => {
            let vec = perceus_ptr::PerceusPtr::make_mut(v);
            vec.extend(ins.iter().map(|&x| x as i64));
            return crate::mk_int(vec.len() as i64);
        }
        (crate::Value::IntArray(ins), PurustSTBuf::Empty) => {
            let len = ins.len();
            *buf = PurustSTBuf::Ints(perceus_ptr::PerceusPtr::new(ins.as_ref().clone()));
            return crate::mk_int(len as i64);
        }
        (crate::Value::IntArray(ins), PurustSTBuf::Ints(v)) => {
            let vec = perceus_ptr::PerceusPtr::make_mut(v);
            vec.extend_from_slice(ins.as_slice());
            return crate::mk_int(vec.len() as i64);
        }
        (crate::Value::NumberArray(ins), PurustSTBuf::Empty) => {
            let len = ins.len();
            *buf = PurustSTBuf::Numbers(perceus_ptr::PerceusPtr::new(ins.as_ref().clone()));
            return crate::mk_int(len as i64);
        }
        (crate::Value::NumberArray(ins), PurustSTBuf::Numbers(v)) => {
            let vec = perceus_ptr::PerceusPtr::make_mut(v);
            vec.extend_from_slice(ins.as_slice());
            return crate::mk_int(vec.len() as i64);
        }
        _ => {}
    }
    let inserted = inserted.unwrap_array();
    let boxed = buf.to_boxed();
    let vec = perceus_ptr::PerceusPtr::make_mut(boxed);
    vec.extend(inserted.iter().cloned());
    crate::mk_int(vec.len() as i64)
}

pub fn Data_Array_ST_pushAllImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Static(Data_Array_ST_pushAll_now))
}

pub fn Data_Array_ST_unshiftAllImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Static(|inserted, array| {
        let cell = purust_st_array(&array);
        let mut buf = cell.lock();
        match (inserted.resolve(), &mut *buf) {
            (crate::Value::Int32Array(ins), PurustSTBuf::Empty) => {
                let len = ins.len();
                *buf = PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::new(ins.as_ref().clone()));
                return crate::mk_int(len as i64);
            }
            (crate::Value::Int32Array(ins), PurustSTBuf::Int32s(v)) => {
                let vec = perceus_ptr::PerceusPtr::make_mut(v);
                vec.splice(0..0, ins.iter().copied());
                return crate::mk_int(vec.len() as i64);
            }
            (crate::Value::IntArray(ins), PurustSTBuf::Empty) => {
                let len = ins.len();
                *buf = PurustSTBuf::Ints(perceus_ptr::PerceusPtr::new(ins.as_ref().clone()));
                return crate::mk_int(len as i64);
            }
            (crate::Value::IntArray(ins), PurustSTBuf::Ints(v)) => {
                let vec = perceus_ptr::PerceusPtr::make_mut(v);
                vec.splice(0..0, ins.iter().copied());
                return crate::mk_int(vec.len() as i64);
            }
            (crate::Value::NumberArray(ins), PurustSTBuf::Empty) => {
                let len = ins.len();
                *buf = PurustSTBuf::Numbers(perceus_ptr::PerceusPtr::new(ins.as_ref().clone()));
                return crate::mk_int(len as i64);
            }
            (crate::Value::NumberArray(ins), PurustSTBuf::Numbers(v)) => {
                let vec = perceus_ptr::PerceusPtr::make_mut(v);
                vec.splice(0..0, ins.iter().copied());
                return crate::mk_int(vec.len() as i64);
            }
            _ => {}
        }
        let inserted = inserted.unwrap_array();
        let boxed = buf.to_boxed();
        let vec = perceus_ptr::PerceusPtr::make_mut(boxed);
        vec.splice(0..0, inserted.iter().cloned());
        crate::mk_int(vec.len() as i64)
    }))
}

#[inline]
pub fn Data_Array_ST_splice_now(index: i64, count: i64, inserted: crate::UnknownType, array: crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    let mut buf = cell.lock();
    let length = buf.len();
    let start = if index < 0 {
        length.saturating_sub(index.unsigned_abs() as usize)
    } else {
        (index as usize).min(length)
    };
    let removed = (count.max(0) as usize).min(length - start);

    // Keep Int32Array / IntArray unboxed when splicing ints.
    if matches!(&*buf, PurustSTBuf::Int32s(_) | PurustSTBuf::Empty) {
        let all_i32: Option<Vec<i32>> = match inserted.resolve() {
            crate::Value::EmptyArray => Some(Vec::new()),
            crate::Value::Int32Array(ins) => Some(ins.as_ref().clone()),
            crate::Value::Array(ins) => {
                let mut tmp = Vec::with_capacity(ins.len());
                let mut ok = true;
                for item in ins.iter() {
                    if let crate::Value::Int(n) = item.resolve() {
                        if let Ok(n32) = i32::try_from(*n) {
                            tmp.push(n32);
                        } else {
                            ok = false;
                            break;
                        }
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { Some(tmp) } else { None }
            }
            _ => None,
        };
        if let Some(ins_ints) = all_i32 {
            match &mut *buf {
                PurustSTBuf::Empty => {
                    if !ins_ints.is_empty() {
                        *buf = PurustSTBuf::Int32s(perceus_ptr::PerceusPtr::new(ins_ints));
                    }
                    return crate::Value::EmptyArray;
                }
                PurustSTBuf::Int32s(v) => {
                    let result: Vec<i32> = perceus_ptr::PerceusPtr::make_mut(v).splice(start..start + removed, ins_ints).collect();
                    return crate::mk_int32_array(result);
                }
                _ => unreachable!(),
            }
        }
    }
    if matches!(&*buf, PurustSTBuf::Ints(_) | PurustSTBuf::Empty) {
        let all_ints: Option<Vec<i64>> = match inserted.resolve() {
            crate::Value::EmptyArray => Some(Vec::new()),
            crate::Value::IntArray(ins) => Some(ins.as_ref().clone()),
            crate::Value::Array(ins) => {
                let mut tmp = Vec::with_capacity(ins.len());
                let mut ok = true;
                for item in ins.iter() {
                    if let crate::Value::Int(n) = item.resolve() {
                        tmp.push(*n);
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok { Some(tmp) } else { None }
            }
            _ => None,
        };
        if let Some(ins_ints) = all_ints {
            match &mut *buf {
                PurustSTBuf::Empty => {
                    if !ins_ints.is_empty() {
                        *buf = PurustSTBuf::Ints(perceus_ptr::PerceusPtr::new(ins_ints));
                    }
                    return crate::Value::EmptyArray;
                }
                PurustSTBuf::Ints(v) => {
                    let result: Vec<i64> = perceus_ptr::PerceusPtr::make_mut(v).splice(start..start + removed, ins_ints).collect();
                    return crate::mk_int_array(result);
                }
                _ => unreachable!(),
            }
        }
    }

    let inserted = inserted.unwrap_array();
    let boxed = buf.to_boxed();
    let result = perceus_ptr::PerceusPtr::make_mut(boxed).splice(start..start + removed, inserted.iter().cloned()).collect();
    crate::mk_array(result)
}

pub fn Data_Array_ST_spliceImpl() -> crate::UnknownType {
    crate::Value::Func4(purust_core::Func4::Static(|index, count, inserted, array| {
        Data_Array_ST_splice_now(index.unwrap_int(), count.unwrap_int(), inserted, array)
    }))
}

#[inline]
pub fn Data_Array_ST_sort_ints_asc_now(array: crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    {
        let mut buf = cell.lock();
        match &mut *buf {
            PurustSTBuf::Empty => {}
            PurustSTBuf::Int32s(v) => perceus_ptr::PerceusPtr::make_mut(v).sort_unstable(),
            PurustSTBuf::Ints(v) => perceus_ptr::PerceusPtr::make_mut(v).sort_unstable(),
            _ => perceus_ptr::PerceusPtr::make_mut(buf.to_boxed()).sort_by(|l, r| l.unwrap_int().cmp(&r.unwrap_int())),
        }
    }
    array
}

#[inline]
pub fn Data_Array_ST_sort_ints_desc_now(array: crate::UnknownType) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    {
        let mut buf = cell.lock();
        match &mut *buf {
            PurustSTBuf::Empty => {}
            PurustSTBuf::Int32s(v) => perceus_ptr::PerceusPtr::make_mut(v).sort_unstable_by(|a, b| b.cmp(a)),
            PurustSTBuf::Ints(v) => perceus_ptr::PerceusPtr::make_mut(v).sort_unstable_by(|a, b| b.cmp(a)),
            _ => perceus_ptr::PerceusPtr::make_mut(buf.to_boxed()).sort_by(|l, r| r.unwrap_int().cmp(&l.unwrap_int())),
        }
    }
    array
}

#[inline]
pub fn Data_Array_ST_sort_by_inline<F: FnMut(&crate::UnknownType, &crate::UnknownType) -> std::cmp::Ordering>(
    mut cmp: F,
    array: crate::UnknownType,
) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    {
        let mut buf = cell.lock();
        match &mut *buf {
            PurustSTBuf::Empty => {}
            PurustSTBuf::Int32s(v) => {
                perceus_ptr::PerceusPtr::make_mut(v).sort_by(|&l, &r| cmp(&crate::Value::Int(l as i64), &crate::Value::Int(r as i64)));
            }
            PurustSTBuf::Ints(v) => {
                perceus_ptr::PerceusPtr::make_mut(v).sort_by(|&l, &r| cmp(&crate::Value::Int(l), &crate::Value::Int(r)));
            }
            PurustSTBuf::Numbers(v) => {
                perceus_ptr::PerceusPtr::make_mut(v).sort_by(|&l, &r| cmp(&crate::Value::Number(l), &crate::Value::Number(r)));
            }
            PurustSTBuf::Bools(v) => {
                perceus_ptr::PerceusPtr::make_mut(v).sort_by(|&l, &r| cmp(&crate::Value::Bool(l), &crate::Value::Bool(r)));
            }
            PurustSTBuf::Boxed(v) => {
                perceus_ptr::PerceusPtr::make_mut(v).sort_by(|left, right| cmp(left, right));
            }
        }
    }
    array
}

#[inline]
pub fn Data_Array_ST_sort_with_inline<
    K,
    KF: FnMut(&crate::UnknownType) -> K,
    CF: FnMut(&K, &K) -> std::cmp::Ordering,
>(
    mut key_fn: KF,
    mut cmp: CF,
    array: crate::UnknownType,
) -> crate::UnknownType {
    let cell = purust_st_array(&array);
    {
        let mut buf = cell.lock();
        match &mut *buf {
            PurustSTBuf::Empty => {}
            PurustSTBuf::Int32s(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Int(el as i64)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                *values = perceus_ptr::PerceusPtr::new(out);
            }
            PurustSTBuf::Ints(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Int(el)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                *values = perceus_ptr::PerceusPtr::new(out);
            }
            PurustSTBuf::Numbers(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Number(el)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                *values = perceus_ptr::PerceusPtr::new(out);
            }
            PurustSTBuf::Bools(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, &el) in slice.iter().enumerate() {
                    pairs.push((key_fn(&crate::Value::Bool(el)), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i]);
                }
                *values = perceus_ptr::PerceusPtr::new(out);
            }
            PurustSTBuf::Boxed(values) => {
                let slice = values.as_slice();
                let len = slice.len();
                let mut pairs: Vec<(K, usize)> = Vec::with_capacity(len);
                for (i, el) in slice.iter().enumerate() {
                    pairs.push((key_fn(el), i));
                }
                pairs.sort_unstable_by(|a, b| cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
                let mut out = Vec::with_capacity(len);
                for (_, i) in pairs {
                    out.push(slice[i].clone());
                }
                *values = perceus_ptr::PerceusPtr::new(out);
            }
        }
    }
    array
}

pub fn Data_Array_ST_sortByImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Static(|compare, from_ordering, array| {
        let compare = compare.unwrap_func2();
        let from_ordering = from_ordering.unwrap_func1();
        let cell = purust_st_array(&array);
        {
            let mut buf = cell.lock();
            match &mut *buf {
                PurustSTBuf::Empty => {}
                PurustSTBuf::Int32s(v) => {
                    perceus_ptr::PerceusPtr::make_mut(v).sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Int(left as i64), crate::Value::Int(right as i64)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::Ints(v) => {
                    perceus_ptr::PerceusPtr::make_mut(v).sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Int(left), crate::Value::Int(right)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::Numbers(v) => {
                    perceus_ptr::PerceusPtr::make_mut(v).sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Number(left), crate::Value::Number(right)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::Bools(v) => {
                    perceus_ptr::PerceusPtr::make_mut(v).sort_by(|&left, &right| {
                        from_ordering(compare(crate::Value::Bool(left), crate::Value::Bool(right)))
                            .unwrap_int().cmp(&0)
                    });
                }
                PurustSTBuf::Boxed(v) => {
                    perceus_ptr::PerceusPtr::make_mut(v).sort_by(|left, right| {
                        from_ordering(compare(left.clone(), right.clone()))
                            .unwrap_int().cmp(&0)
                    });
                }
            }
        }
        array
    }))
}

pub fn Data_Array_ST_toAssocArrayImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(|array| {
        let guard = purust_st_array(&array).lock();
        let out: Vec<crate::UnknownType> = match &*guard {
            PurustSTBuf::Empty => Vec::new(),
            PurustSTBuf::Int32s(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_int(value as i64)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::Ints(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_int(value)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::Numbers(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_number(value)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::Bools(values) => values.iter().enumerate().map(|(index, &value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(crate::mk_bool(value)), ..Default::default()
                })
            }).collect(),
            PurustSTBuf::Boxed(values) => values.iter().enumerate().map(|(index, value)| {
                crate::Record_index_value::into_value(crate::Record_index_value {
                    index: Some(crate::mk_int(index as i64)), value: Some(value.clone()), ..Default::default()
                })
            }).collect(),
        };
        crate::mk_array(out)
    }))
}
